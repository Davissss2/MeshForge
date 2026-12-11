// Studio Hub HTTP Routes: Project Folders + Assets, Real-Time AI Live Monitor,
// Human-in-the-Loop Corrections, Snapshot Time-Travel Rollback & 1-Click VFX Auto-Fix.

use serde_json::json;
use std::net::TcpStream;
use std::path::Path;
use std::sync::{mpsc, Arc, RwLock};

use crate::presets::list_presets;
use crate::render::{render_anim_gif_ex, render_png_ex, render_sheet_png};
use crate::scene::SceneEngine;
use crate::ui_maker::{get_ui_template, render_ui_grid_png, UiGridSpec};

use super::project_store::{
    add_human_note, broadcast_workspace, create_project_folder, get_ai_media_bytes,
    get_snapshot_state, load_project_notes_into_workspace, pending_notes_json, push_ai_activity_ex,
    push_ai_media, record_snapshot, resolve_safe_folder, sanitize_file_name, sanitize_slug,
    scan_project_folders, scan_standalone_files, touch_project_manifest, update_human_note,
    workspace, workspace_payload,
};
use super::{read_eng, send_response, write_eng};

fn classify_preset(name: &str) -> &'static str {
    if matches!(name, "lich_warden" | "royal_knight" | "voxel_dragon" | "boss_dragon" | "robot") {
        "Bosses & Voxel"
    } else if name.starts_with("vfx_") {
        "Anime VFX"
    } else if name.starts_with("roblox_") || name == "hero_rig" {
        "Roblox Rigs"
    } else if name.starts_with("armory_")
        || matches!(
            name,
            "sword" | "sci_fi_rifle" | "pixel_cannon" | "cartoon_sword" | "crystal_potion" | "knight_banner"
        )
    {
        "Weapons & Props"
    } else if name.starts_with("food_") || matches!(name, "lucky_clover" | "shop_basket" | "cartoon_coin") {
        "Game UI Icons"
    } else {
        "Worlds & Vehicles"
    }
}

pub(super) fn try_handle_studio_route(
    stream: &mut TcpStream,
    method: &str,
    path: &str,
    query: &[(String, String)],
    body: &[u8],
    origin: Option<&str>,
    engine: &Arc<RwLock<SceneEngine>>,
    sse_tx: &mpsc::Sender<String>,
) -> bool {
    match (method, path) {
        ("GET", "/api/workspace") => {
            let bytes = serde_json::to_vec(&workspace_payload()).unwrap_or_default();
            send_response(stream, "200 OK", "application/json", &bytes, origin);
            true
        }
        ("GET", "/api/ai/feedback") => {
            let bytes = serde_json::to_vec(&pending_notes_json()).unwrap_or_default();
            send_response(stream, "200 OK", "application/json", &bytes, origin);
            true
        }
        ("GET", "/api/ai/activity") => {
            let bytes = serde_json::to_vec(&workspace_payload()).unwrap_or_default();
            send_response(stream, "200 OK", "application/json", &bytes, origin);
            true
        }
        ("POST", "/api/ai/activity") => {
            let v = serde_json::from_slice::<serde_json::Value>(body).unwrap_or_else(|_| json!({}));
            let status = v.get("status").and_then(|x| x.as_str()).unwrap_or("done");
            let tool = v.get("tool").and_then(|x| x.as_str()).unwrap_or("scene_exec");
            let summary = v.get("summary").and_then(|x| x.as_str()).unwrap_or("");
            let detail = v.get("detail").and_then(|x| x.as_str()).unwrap_or("");
            let duration_ms = v.get("duration_ms").and_then(|x| x.as_u64()).unwrap_or(0);
            let (ver, obj_count, snap_state) = {
                let eng = read_eng(engine);
                let is_mut = matches!(
                    tool,
                    "scene_exec" | "scene_preset" | "scene_texture" | "scene_load" | "vfx_audit"
                );
                let st = if status == "done" && is_mut {
                    Some(eng.state.clone())
                } else {
                    None
                };
                (eng.state.version, eng.state.objects.len(), st)
            };
            let req_ver = v.get("version").and_then(|x| x.as_u64()).unwrap_or(ver);
            let step_id = snap_state.map(|st| record_snapshot(summary, tool, st));
            let ev = push_ai_activity_ex(
                status,
                tool,
                summary,
                detail,
                duration_ms,
                req_ver,
                obj_count,
                step_id,
                sse_tx,
            );
            let bytes = serde_json::to_vec(&json!({ "ok": true, "event": ev })).unwrap_or_default();
            send_response(stream, "200 OK", "application/json", &bytes, origin);
            true
        }
        ("POST", "/api/ai/activity/clear") => {
            if let Ok(mut g) = workspace().lock() {
                g.active_ai = None;
                g.history.clear();
            }
            let _ = sse_tx.send(json!({ "ai_event": { "status": "cleared" } }).to_string());
            send_response(stream, "200 OK", "application/json", b"{\"ok\":true}", origin);
            true
        }
        ("GET", "/api/ai/media") => {
            let list = workspace()
                .lock()
                .map(|g| g.media.iter().map(|m| m.meta.clone()).collect::<Vec<_>>())
                .unwrap_or_default();
            let b = serde_json::to_vec(&json!({ "media": list })).unwrap_or_default();
            send_response(stream, "200 OK", "application/json", &b, origin);
            true
        }
        ("GET", "/api/ai/media/file") => {
            let id = query.iter().find(|(k, _)| k == "id").and_then(|(_, v)| v.parse::<u64>().ok()).unwrap_or(0);
            match get_ai_media_bytes(id) {
                Some((mime, bytes)) => send_response(stream, "200 OK", &mime, &bytes, origin),
                None => send_response(stream, "404 Not Found", "text/plain", b"Media not found", origin),
            }
            true
        }
        ("POST", "/api/ai/media/clear") => {
            if let Ok(mut g) = workspace().lock() {
                g.media.clear();
            }
            broadcast_workspace(sse_tx);
            send_response(stream, "200 OK", "application/json", b"{\"ok\":true}", origin);
            true
        }
        ("POST", "/api/ai/media") => {
            let q_title = query.iter().find(|(k, _)| k == "title").map(|(_, v)| v.as_str()).unwrap_or("");
            let q_msg = query.iter().find(|(k, _)| k == "message").map(|(_, v)| v.as_str()).unwrap_or("");
            let q_file = query.iter().find(|(k, _)| k == "filename").map(|(_, v)| v.as_str()).unwrap_or("");
            let q_mime = query.iter().find(|(k, _)| k == "mime").map(|(_, v)| v.as_str()).unwrap_or("");

            // Raw PNG/GIF binary upload OR JSON live capture trigger
            let is_png = body.starts_with(b"\x89PNG");
            let is_gif = body.starts_with(b"GIF8");
            if is_png || is_gif {
                let mime = if is_gif || q_mime.contains("gif") { "image/gif" } else { "image/png" };
                let meta = push_ai_media(q_title, q_msg, mime, q_file, body.to_vec(), sse_tx);
                let b = serde_json::to_vec(&json!({ "ok": true, "media": meta })).unwrap_or_default();
                send_response(stream, "200 OK", "application/json", &b, origin);
                return true;
            }
            let v = serde_json::from_slice::<serde_json::Value>(body).unwrap_or_else(|_| json!({}));
            let title = v.get("title").and_then(|x| x.as_str()).unwrap_or(q_title);
            let message = v.get("message").and_then(|x| x.as_str()).unwrap_or(q_msg);
            let capture = v.get("capture").and_then(|x| x.as_str()).unwrap_or("png");
            let snap = read_eng(engine).snapshot_for_read();
            let (mime, fname, data) = match capture {
                "gif" => ("image/gif", "preview_anim.gif", render_anim_gif_ex(&snap, 360, 270, 20, 15, false, false)),
                "sheet" => ("image/png", "preview_4views.png", render_sheet_png(&snap, 640)),
                _ => ("image/png", "preview_scene.png", render_png_ex(&snap, 768, 576, 512, 768)),
            };
            let meta = push_ai_media(title, message, mime, fname, data, sse_tx);
            let b = serde_json::to_vec(&json!({ "ok": true, "media": meta })).unwrap_or_default();
            send_response(stream, "200 OK", "application/json", &b, origin);
            true
        }
        ("POST", "/api/workspace/ai-pause") => {
            let v = serde_json::from_slice::<serde_json::Value>(body).unwrap_or_else(|_| json!({}));
            let paused = v.get("paused").and_then(|x| x.as_bool()).unwrap_or(false);
            if let Ok(mut g) = workspace().lock() {
                g.ai_paused = paused;
            }
            broadcast_workspace(sse_tx);
            let b = serde_json::to_vec(&json!({ "ok": true, "ai_paused": paused })).unwrap_or_default();
            send_response(stream, "200 OK", "application/json", &b, origin);
            true
        }
        ("POST", "/api/workspace/note") => {
            let v = serde_json::from_slice::<serde_json::Value>(body).unwrap_or_else(|_| json!({}));
            let text = v.get("text").and_then(|x| x.as_str()).unwrap_or("").trim();
            if text.is_empty() {
                send_response(stream, "400 Bad Request", "application/json", b"{\"ok\":false,\"error\":\"empty note\"}", origin);
                return true;
            }
            let target_obj = v.get("target_obj").and_then(|x| x.as_str()).map(|s| s.to_string());
            let note = add_human_note(text, target_obj, sse_tx);
            let b = serde_json::to_vec(&json!({ "ok": true, "note": note })).unwrap_or_default();
            send_response(stream, "200 OK", "application/json", &b, origin);
            true
        }
        ("POST", "/api/workspace/note/update") => {
            let v = serde_json::from_slice::<serde_json::Value>(body).unwrap_or_else(|_| json!({}));
            let id = v.get("id").and_then(|x| x.as_u64()).unwrap_or(0);
            let action = v.get("action").and_then(|x| x.as_str()).unwrap_or("resolve");
            let ok = update_human_note(id, action, sse_tx);
            let b = serde_json::to_vec(&json!({ "ok": ok })).unwrap_or_default();
            send_response(stream, "200 OK", "application/json", &b, origin);
            true
        }
        ("POST", "/api/workspace/restore") => {
            let v = serde_json::from_slice::<serde_json::Value>(body).unwrap_or_else(|_| json!({}));
            let step_id = v.get("step_id").and_then(|x| x.as_u64()).unwrap_or(0);
            let Some(restored) = get_snapshot_state(step_id) else {
                send_response(stream, "404 Not Found", "application/json", b"{\"ok\":false,\"error\":\"snapshot not found\"}", origin);
                return true;
            };
            let ver = {
                let mut eng = write_eng(engine);
                eng.restore_state(restored)
            };
            let _ = sse_tx.send(format!("{{\"version\":{}}}", ver));
            let b = serde_json::to_vec(&json!({ "ok": true, "version": ver })).unwrap_or_default();
            send_response(stream, "200 OK", "application/json", &b, origin);
            true
        }
        ("POST", "/api/workspace/select") => {
            let v = serde_json::from_slice::<serde_json::Value>(body).unwrap_or_else(|_| json!({}));
            let proj = v.get("project").and_then(|x| x.as_str()).map(sanitize_slug).filter(|s| !s.is_empty());
            let asset = v.get("asset").and_then(|x| x.as_str()).map(sanitize_file_name).filter(|s| !s.is_empty());
            let keep_asset = v.get("asset").is_none();
            if let Ok(mut g) = workspace().lock() {
                let same_proj = g.active_project == proj;
                g.active_project = proj.clone();
                if !keep_asset || !same_proj {
                    g.active_asset = asset.clone();
                }
            }
            if let Some(ref slug) = proj {
                load_project_notes_into_workspace(slug);
            }
            broadcast_workspace(sse_tx);
            let b = serde_json::to_vec(&json!({ "ok": true, "active_project": proj, "active_asset": asset })).unwrap_or_default();
            send_response(stream, "200 OK", "application/json", &b, origin);
            true
        }
        ("GET", "/api/projects") => {
            let folders = scan_project_folders();
            let standalone = scan_standalone_files();
            let presets: Vec<serde_json::Value> = list_presets()
                .into_iter()
                .map(|(name, desc)| {
                    json!({
                        "name": name,
                        "desc": desc,
                        "category": classify_preset(name),
                        "thumb": format!("/api/icon.png?preset={}&res=192", name)
                    })
                })
                .collect();
            let (ap, aa) = workspace()
                .lock()
                .map(|g| (g.active_project.clone(), g.active_asset.clone()))
                .unwrap_or((None, None));
            let bytes = serde_json::to_vec(&json!({
                "folders": folders,
                "projects": standalone,
                "presets": presets,
                "active_project": ap,
                "active_asset": aa
            }))
            .unwrap_or_default();
            send_response(stream, "200 OK", "application/json", &bytes, origin);
            true
        }
        ("POST", "/api/projects/create") => {
            let v = serde_json::from_slice::<serde_json::Value>(body).unwrap_or_else(|_| json!({}));
            let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("").trim();
            let kind = v.get("kind").and_then(|x| x.as_str()).unwrap_or("all");
            let desc = v.get("description").and_then(|x| x.as_str()).unwrap_or("");
            let starter = v.get("starter").and_then(|x| x.as_str()).unwrap_or("");
            let save_cur = v.get("save_current").and_then(|x| x.as_bool()).unwrap_or(false);
            let asset_raw = v.get("asset_name").and_then(|x| x.as_str()).unwrap_or("escena_principal");
            match create_project_folder(name, kind, desc) {
                Ok(manifest) => {
                    let mut saved_asset: Option<String> = None;
                    let mut next_ver: Option<u64> = None;
                    let dir = Path::new("projects").join(&manifest.id);

                    // Optional 1-click starter initialization by project type
                    let starter_dsl = match starter {
                        "model" => Some("clear; env studio; rbox bloque_base 1.2,1.2,1.2,0.1,3 @0,0.6,0; cam auto hero"),
                        "vfx" => Some("clear; preset roblox_r6_studs; fx_anime hollow_purple hp c1=#f59e0b c2=#ef4444 scale=1.0 t_fire=0.45 parent=@r6:RightHand; cam auto hero"),
                        "anim" => Some("clear; preset roblox_r6_studs; anim_preset r6 idle; cam auto hero"),
                        "voxel" => Some("clear; preset royal_knight; cam auto hero"),
                        _ => None,
                    };

                    if starter == "ui" {
                        if let Some(spec) = get_ui_template("roblox_store") {
                            let fname = "interfaz_ui.ui.json".to_string();
                            if let Ok(txt) = serde_json::to_string_pretty(&spec) {
                                let _ = std::fs::write(dir.join(&fname), txt);
                                let png = render_ui_grid_png(&spec);
                                let _ = std::fs::write(dir.join("interfaz_ui.thumb.png"), png);
                                touch_project_manifest(&manifest.id, Some(&fname));
                                saved_asset = Some(fname);
                            }
                        }
                    } else if let Some(dsl) = starter_dsl {
                        let (ver, snap) = {
                            let mut eng = write_eng(engine);
                            let rep = eng.exec(dsl);
                            (rep.version, eng.snapshot_for_read())
                        };
                        next_ver = Some(ver);
                        let stem = match starter {
                            "vfx" => "efecto_vfx",
                            "anim" => "animacion_rig",
                            "voxel" => "modelo_voxel",
                            _ => "modelo_principal",
                        };
                        let mf_path = dir.join(format!("{}.mf", stem));
                        let thumb_path = dir.join(format!("{}.thumb.png", stem));
                        if snap.save_project_file(&mf_path.to_string_lossy()).is_ok() {
                            let png = render_png_ex(&snap, 320, 240, 256, 384);
                            let _ = std::fs::write(&thumb_path, &png);
                            let fname = format!("{}.mf", stem);
                            touch_project_manifest(&manifest.id, Some(&fname));
                            saved_asset = Some(fname);
                        }
                    } else if save_cur {
                        let safe_a = sanitize_slug(asset_raw);
                        let stem = if safe_a.is_empty() { "escena_principal".to_string() } else { safe_a };
                        let mf_path = dir.join(format!("{}.mf", stem));
                        let thumb_path = dir.join(format!("{}.thumb.png", stem));
                        let snap = read_eng(engine).snapshot_for_read();
                        if snap.save_project_file(&mf_path.to_string_lossy()).is_ok() {
                            let png = render_png_ex(&snap, 320, 240, 256, 384);
                            let _ = std::fs::write(&thumb_path, &png);
                            let fname = format!("{}.mf", stem);
                            touch_project_manifest(&manifest.id, Some(&fname));
                            saved_asset = Some(fname);
                        }
                    }

                    if let Ok(mut g) = workspace().lock() {
                        g.active_project = Some(manifest.id.clone());
                        g.active_asset = saved_asset.clone();
                    }
                    if let Some(ver) = next_ver {
                        let _ = sse_tx.send(format!("{{\"version\":{}}}", ver));
                    }
                    broadcast_workspace(sse_tx);
                    let b = serde_json::to_vec(&json!({
                        "ok": true, "project": manifest, "active_asset": saved_asset, "version": next_ver
                    }))
                    .unwrap_or_default();
                    send_response(stream, "200 OK", "application/json", &b, origin);
                }
                Err(e) => {
                    let b = serde_json::to_vec(&json!({ "ok": false, "error": e })).unwrap_or_default();
                    send_response(stream, "400 Bad Request", "application/json", &b, origin);
                }
            }
            true
        }
        ("POST", "/api/projects/save-ui") => {
            let v = serde_json::from_slice::<serde_json::Value>(body).unwrap_or_else(|_| json!({}));
            let raw_name = v.get("name").and_then(|x| x.as_str()).unwrap_or("pantalla_ui");
            let raw_proj = v.get("project").and_then(|x| x.as_str()).map(sanitize_slug).filter(|s| !s.is_empty());
            let safe = sanitize_slug(raw_name.trim_end_matches(".ui.json").trim_end_matches(".json"));
            let Some(spec_val) = v.get("spec") else {
                send_response(stream, "400 Bad Request", "application/json", b"{\"ok\":false,\"error\":\"missing spec\"}", origin);
                return true;
            };
            let Ok(spec) = serde_json::from_value::<UiGridSpec>(spec_val.clone()) else {
                send_response(stream, "400 Bad Request", "application/json", b"{\"ok\":false,\"error\":\"invalid ui spec\"}", origin);
                return true;
            };
            if safe.is_empty() {
                send_response(stream, "400 Bad Request", "application/json", b"{\"ok\":false,\"error\":\"nombre invalido\"}", origin);
                return true;
            }
            let (dir, folder_rel, proj_slug) = if let Some(slug) = raw_proj {
                let d = Path::new("projects").join(&slug);
                let _ = std::fs::create_dir_all(&d);
                (d, format!("projects/{}", slug), Some(slug))
            } else {
                let d = Path::new("projects").to_path_buf();
                let _ = std::fs::create_dir_all(&d);
                (d, "projects".to_string(), None)
            };
            let fname = format!("{}.ui.json", safe);
            let txt = serde_json::to_string_pretty(&spec).unwrap_or_default();
            if let Err(e) = std::fs::write(dir.join(&fname), &txt) {
                let b = serde_json::to_vec(&json!({ "ok": false, "error": e.to_string() })).unwrap_or_default();
                send_response(stream, "500 Internal Server Error", "application/json", &b, origin);
                return true;
            }
            let png = render_ui_grid_png(&spec);
            let _ = std::fs::write(dir.join(format!("{}.thumb.png", safe)), png);
            if let Some(ref slug) = proj_slug {
                touch_project_manifest(slug, Some(&fname));
            }
            broadcast_workspace(sse_tx);
            let b = serde_json::to_vec(&json!({
                "ok": true, "file": fname, "folder": folder_rel, "project": proj_slug
            }))
            .unwrap_or_default();
            send_response(stream, "200 OK", "application/json", &b, origin);
            true
        }
        ("GET", "/api/projects/thumb.png") => {
            let folder = query.iter().find(|(k, _)| k == "folder").map(|(_, v)| v.as_str()).unwrap_or("projects");
            let raw_name = query.iter().find(|(k, _)| k == "name").map(|(_, v)| v.as_str()).unwrap_or("");
            let safe = sanitize_file_name(raw_name);
            let Some((dir, _)) = resolve_safe_folder(folder) else {
                send_response(stream, "404 Not Found", "text/plain", b"Not found", origin);
                return true;
            };
            if safe.is_empty() {
                send_response(stream, "404 Not Found", "text/plain", b"Not found", origin);
                return true;
            }
            let p = dir.join(format!("{}.thumb.png", safe));
            match std::fs::read(&p) {
                Ok(png) => send_response(stream, "200 OK", "image/png", &png, origin),
                Err(_) => send_response(stream, "404 Not Found", "text/plain", b"Not found", origin),
            }
            true
        }
        ("GET", "/api/projects/file") => {
            let folder = query.iter().find(|(k, _)| k == "folder").map(|(_, v)| v.as_str()).unwrap_or("projects");
            let raw_file = query.iter().find(|(k, _)| k == "file").map(|(_, v)| v.as_str()).unwrap_or("");
            let safe = sanitize_file_name(raw_file);
            let Some((dir, _)) = resolve_safe_folder(folder) else {
                send_response(stream, "404 Not Found", "text/plain", b"Not found", origin);
                return true;
            };
            if safe.is_empty() {
                send_response(stream, "404 Not Found", "text/plain", b"Not found", origin);
                return true;
            }
            let low = safe.to_ascii_lowercase();
            let ctype = if low.ends_with(".png") {
                "image/png"
            } else if low.ends_with(".gif") {
                "image/gif"
            } else if low.ends_with(".json") {
                "application/json"
            } else {
                "application/octet-stream"
            };
            match std::fs::read(dir.join(&safe)) {
                Ok(bytes) => send_response(stream, "200 OK", ctype, &bytes, origin),
                Err(_) => send_response(stream, "404 Not Found", "text/plain", b"Not found", origin),
            }
            true
        }
        ("POST", "/api/projects/save") => {
            let v = serde_json::from_slice::<serde_json::Value>(body).unwrap_or_else(|_| json!({}));
            let raw_name = v.get("name").and_then(|x| x.as_str()).unwrap_or("modelo");
            let raw_proj = v.get("project").and_then(|x| x.as_str()).map(sanitize_slug).filter(|s| !s.is_empty());
            let safe = sanitize_slug(raw_name.trim_end_matches(".mf").trim_end_matches(".mforge"));
            if safe.is_empty() {
                send_response(stream, "400 Bad Request", "application/json", b"{\"ok\":false,\"error\":\"nombre invalido\"}", origin);
                return true;
            }
            let (dir, folder_rel, proj_slug) = if let Some(slug) = raw_proj {
                let d = Path::new("projects").join(&slug);
                let _ = std::fs::create_dir_all(&d);
                (d, format!("projects/{}", slug), Some(slug))
            } else {
                let d = Path::new("projects").to_path_buf();
                let _ = std::fs::create_dir_all(&d);
                (d, "projects".to_string(), None)
            };
            let fname = format!("{}.mf", safe);
            let file_path = dir.join(&fname);
            let thumb_path = dir.join(format!("{}.thumb.png", safe));
            let snap = read_eng(engine).snapshot_for_read();
            match snap.save_project_file(&file_path.to_string_lossy()) {
                Ok(bytes_written) => {
                    let png = render_png_ex(&snap, 320, 240, 256, 384);
                    let _ = std::fs::write(&thumb_path, &png);
                    if let Some(ref slug) = proj_slug {
                        touch_project_manifest(slug, Some(&fname));
                    }
                    if let Ok(mut g) = workspace().lock() {
                        if proj_slug.is_some() {
                            g.active_project = proj_slug.clone();
                        }
                        g.active_asset = Some(fname.clone());
                    }
                    broadcast_workspace(sse_tx);
                    let resp = json!({
                        "ok": true,
                        "name": safe,
                        "file": fname,
                        "folder": folder_rel,
                        "project": proj_slug,
                        "bytes": bytes_written,
                        "thumb": format!("/api/projects/thumb.png?folder={}&name={}", folder_rel, safe)
                    });
                    let b = serde_json::to_vec(&resp).unwrap_or_default();
                    send_response(stream, "200 OK", "application/json", &b, origin);
                }
                Err(e) => {
                    let b = serde_json::to_vec(&json!({ "ok": false, "error": e })).unwrap_or_default();
                    send_response(stream, "500 Internal Server Error", "application/json", &b, origin);
                }
            }
            true
        }
        ("POST", "/api/projects/open") => {
            let v = serde_json::from_slice::<serde_json::Value>(body).unwrap_or_else(|_| json!({}));
            let folder = v.get("folder").and_then(|x| x.as_str()).unwrap_or("projects");
            let raw_file = v.get("file").and_then(|x| x.as_str()).unwrap_or("");
            let safe = sanitize_file_name(raw_file);
            let Some((dir, proj_slug)) = resolve_safe_folder(folder) else {
                send_response(stream, "400 Bad Request", "application/json", b"{\"ok\":false,\"error\":\"carpeta invalida\"}", origin);
                return true;
            };
            if safe.is_empty() {
                send_response(stream, "400 Bad Request", "application/json", b"{\"ok\":false,\"error\":\"archivo invalido\"}", origin);
                return true;
            }
            let path_buf = dir.join(&safe);
            let low = safe.to_ascii_lowercase();
            let res: Result<(u64, String), String> = if low.ends_with(".mf") {
                let mut eng = write_eng(engine);
                eng.load_project_file(&path_buf.to_string_lossy())
                    .map(|_| (eng.state.version, eng.summarize()))
            } else if low.ends_with(".glb") || low.ends_with(".obj") {
                match std::fs::read(&path_buf) {
                    Ok(bytes) => {
                        let (stem, ext) = safe.rsplit_once('.').unwrap_or((&safe, "glb"));
                        let mut eng = write_eng(engine);
                        eng.exec("clear");
                        eng.import_mesh_bytes(stem, ext, &bytes)
                            .map(|(_, _, _, ver)| (ver, eng.summarize()))
                    }
                    Err(e) => Err(format!("read failed: {}", e)),
                }
            } else {
                match std::fs::read_to_string(&path_buf) {
                    Ok(code) => {
                        let mut eng = write_eng(engine);
                        let rep = eng.exec(&format!("clear\n{}", code));
                        Ok((rep.version, rep.summary))
                    }
                    Err(e) => Err(format!("read failed: {}", e)),
                }
            };
            match res {
                Ok((ver, summary)) => {
                    if let Some(ref slug) = proj_slug {
                        touch_project_manifest(slug, Some(&safe));
                        load_project_notes_into_workspace(slug);
                    }
                    if let Ok(mut g) = workspace().lock() {
                        g.active_project = proj_slug.clone();
                        g.active_asset = Some(safe.clone());
                    }
                    let _ = sse_tx.send(format!("{{\"version\":{}}}", ver));
                    broadcast_workspace(sse_tx);
                    let b = serde_json::to_vec(&json!({
                        "ok": true, "version": ver, "summary": summary,
                        "project": proj_slug, "asset": safe
                    }))
                    .unwrap_or_default();
                    send_response(stream, "200 OK", "application/json", &b, origin);
                }
                Err(e) => {
                    let b = serde_json::to_vec(&json!({ "ok": false, "error": e })).unwrap_or_default();
                    send_response(stream, "400 Bad Request", "application/json", &b, origin);
                }
            }
            true
        }
        ("POST", "/api/projects/delete") => {
            let v = serde_json::from_slice::<serde_json::Value>(body).unwrap_or_else(|_| json!({}));
            if let Some(proj_raw) = v.get("delete_project").and_then(|x| x.as_str()) {
                let slug = sanitize_slug(proj_raw);
                if slug.is_empty() {
                    send_response(stream, "400 Bad Request", "application/json", b"{\"ok\":false,\"error\":\"invalid project\"}", origin);
                    return true;
                }
                let dir = Path::new("projects").join(&slug);
                let _ = std::fs::remove_dir_all(&dir);
                if let Ok(mut g) = workspace().lock() {
                    if g.active_project.as_deref() == Some(slug.as_str()) {
                        g.active_project = None;
                        g.active_asset = None;
                    }
                }
                broadcast_workspace(sse_tx);
                send_response(stream, "200 OK", "application/json", b"{\"ok\":true}", origin);
                return true;
            }
            let folder = v.get("folder").and_then(|x| x.as_str()).unwrap_or("projects");
            let raw_file = v.get("file").and_then(|x| x.as_str()).unwrap_or("");
            let safe = sanitize_file_name(raw_file);
            let Some((dir, _)) = resolve_safe_folder(folder) else {
                send_response(stream, "400 Bad Request", "application/json", b"{\"ok\":false,\"error\":\"invalid folder\"}", origin);
                return true;
            };
            if safe.is_empty() {
                send_response(stream, "400 Bad Request", "application/json", b"{\"ok\":false,\"error\":\"invalid file\"}", origin);
                return true;
            }
            let _ = std::fs::remove_file(dir.join(&safe));
            let stem = safe.trim_end_matches(".ui.json").trim_end_matches(".mforge").trim_end_matches(".mf").trim_end_matches(".json");
            let _ = std::fs::remove_file(dir.join(format!("{}.thumb.png", stem)));
            broadcast_workspace(sse_tx);
            send_response(stream, "200 OK", "application/json", b"{\"ok\":true}", origin);
            true
        }
        ("POST", "/api/vfx/autofix") => {
            let (fixed, audit, ver) = {
                let mut eng = write_eng(engine);
                let fixed = eng.auto_fix_vfx();
                let audit = eng.audit_vfx_ex(12, &[], None);
                (fixed, audit, eng.state.version)
            };
            let _ = sse_tx.send(format!("{{\"version\":{}}}", ver));
            let b = serde_json::to_vec(&json!({ "ok": true, "fixed": fixed, "audit": audit, "version": ver })).unwrap_or_default();
            send_response(stream, "200 OK", "application/json", &b, origin);
            true
        }
        _ => false,
    }
}
