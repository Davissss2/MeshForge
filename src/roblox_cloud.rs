// Direct Roblox Open Cloud Assets API v1 Uploader (0 extra crates, content-hash deduplication cache)
// Uploads PNG 3D icons/UI textures & GLB/FBX 3D models -> returns live rbxassetid://<id>

use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

const CACHE_FILE: &str = ".meshforge_roblox_cache.json";

#[derive(Clone, Debug)]
pub struct RobloxCloudConfig {
    pub api_key: String,
    pub creator_id: String,
    pub is_group: bool,
}

impl RobloxCloudConfig {
    pub fn from_env_or(api_key: Option<&str>, creator_id: Option<&str>, is_group: bool) -> Result<Self, String> {
        let key = api_key
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| std::env::var("ROBLOX_API_KEY").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()))
            .ok_or_else(|| "Missing Roblox Open Cloud API key (set ROBLOX_API_KEY or pass --api-key)".to_string())?;
        let cid = creator_id
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| std::env::var("ROBLOX_CREATOR_ID").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()))
            .ok_or_else(|| "Missing Roblox Creator User/Group ID (set ROBLOX_CREATOR_ID or pass --creator-id)".to_string())?;
        Ok(Self { api_key: key, creator_id: cid, is_group })
    }
}

#[derive(Clone, Debug)]
pub struct RobloxUploadResult {
    pub asset_id: String,
    pub rbx_url: String,
    pub cached: bool,
}

fn fnv1a_hex(data: &[u8]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in data {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{:016x}_{}", h, data.len())
}

fn load_cache() -> HashMap<String, String> {
    fs::read_to_string(CACHE_FILE)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_cache(map: &HashMap<String, String>) {
    if let Ok(s) = serde_json::to_string_pretty(map) {
        let _ = fs::write(CACHE_FILE, s);
    }
}

fn curl_bin() -> &'static str {
    if cfg!(windows) { "curl.exe" } else { "curl" }
}

fn run_curl_with_key(api_key: &str, args: &[&str]) -> Result<(u16, String, String), String> {
    let mut child = Command::new(curl_bin())
        .args(["-sS", "--connect-timeout", "10", "--max-time", "45", "-w", "\n%{http_code}", "-K", "-"])
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed invoking {}: {}", curl_bin(), e))?;
    if let Some(mut stdin) = child.stdin.take() {
        let safe_key: String = api_key.chars().filter(|&c| c != '"' && c != '\n' && c != '\r').collect();
        let _ = writeln!(stdin, "header = \"x-api-key: {}\"", safe_key);
    }
    let out = child.wait_with_output().map_err(|e| format!("curl wait failed: {}", e))?;
    let raw = String::from_utf8_lossy(&out.stdout).to_string();
    let err = String::from_utf8_lossy(&out.stderr).to_string();
    if !out.status.success() {
        return Err(format!("Roblox upload curl error: {} {}", err, raw));
    }
    let (body, code_str) = raw.rsplit_once('\n').unwrap_or((raw.as_str(), "0"));
    let status = code_str.trim().parse::<u16>().unwrap_or(0);
    Ok((status, body.to_string(), err))
}

pub fn upload_asset_bytes(
    cfg: &RobloxCloudConfig,
    display_name: &str,
    asset_type: &str, // "Image" | "Decal" | "Model"
    filename: &str,
    mime: &str,
    bytes: &[u8],
) -> Result<RobloxUploadResult, String> {
    let key_hash = format!("{}:{}:{}", cfg.creator_id, asset_type, fnv1a_hex(bytes));
    let mut cache = load_cache();
    if let Some(aid) = cache.get(&key_hash) {
        return Ok(RobloxUploadResult {
            asset_id: aid.clone(),
            rbx_url: format!("rbxassetid://{}", aid),
            cached: true,
        });
    }

    let tmp_dir = std::env::temp_dir();
    let safe_name: String = filename.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' { c } else { '_' }).collect();
    let tmp_path = tmp_dir.join(format!("mf_rbx_{}_{}", fnv1a_hex(bytes), safe_name));
    fs::write(&tmp_path, bytes).map_err(|e| format!("temp write failed: {}", e))?;

    let creator_obj = if cfg.is_group {
        json!({ "groupId": cfg.creator_id })
    } else {
        json!({ "userId": cfg.creator_id })
    };
    let req_json = json!({
        "assetType": asset_type,
        "displayName": display_name.chars().take(50).collect::<String>(),
        "description": "Generated & published by MeshForge",
        "creationContext": { "creator": creator_obj }
    })
    .to_string();

    let req_arg = format!("request={}", req_json);
    let file_arg = format!("fileContent=@{};type={}", tmp_path.to_string_lossy(), mime);
    let mut body = String::new();
    let mut last_err = String::new();
    for attempt in 0..3u32 {
        match run_curl_with_key(
            &cfg.api_key,
            &["-X", "POST", "https://apis.roblox.com/assets/v1/assets", "-F", &req_arg, "-F", &file_arg],
        ) {
            Ok((status, b, _)) if status == 429 || status >= 500 => {
                last_err = format!("HTTP {}: {}", status, b);
                thread::sleep(Duration::from_millis(800 * (1u64 << attempt)));
            }
            Ok((status, b, _)) if status >= 400 => {
                let _ = fs::remove_file(&tmp_path);
                return Err(format!("Roblox Open Cloud HTTP {}: {}", status, b));
            }
            Ok((_, b, _)) => {
                body = b;
                last_err.clear();
                break;
            }
            Err(e) => {
                last_err = e;
                thread::sleep(Duration::from_millis(600 * (1u64 << attempt)));
            }
        }
    }
    let _ = fs::remove_file(&tmp_path);
    if !last_err.is_empty() {
        return Err(last_err);
    }

    let val: Value = serde_json::from_str(&body)
        .map_err(|e| format!("Invalid Roblox API JSON ({}): {}", e, body))?;

    if let Some(msg) = val.get("message").and_then(|v| v.as_str()) {
        return Err(format!("Roblox Open Cloud error: {}", msg));
    }

    // Immediate response or async operation polling (up to ~40s for GLB/FBX assets)
    let mut asset_id = val
        .pointer("/response/assetId")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    if asset_id.is_none() {
        let op_path = val
            .get("path")
            .and_then(|v| v.as_str())
            .map(|s| s.trim_start_matches('/').to_string())
            .or_else(|| val.get("operationId").and_then(|v| v.as_str()).map(|id| format!("operations/{}", id)));

        if let Some(op) = op_path {
            let poll_url = if op.starts_with("assets/v1/") {
                format!("https://apis.roblox.com/{}", op)
            } else {
                format!("https://apis.roblox.com/assets/v1/{}", op)
            };
            for step in 0..28u32 {
                let wait_ms = if step < 8 { 900 } else { 1500 };
                thread::sleep(Duration::from_millis(wait_ms));
                if let Ok((status, pbody, _)) = run_curl_with_key(&cfg.api_key, &[&poll_url]) {
                    if status == 429 || status >= 500 { continue; }
                    if let Ok(pv) = serde_json::from_str::<Value>(&pbody) {
                        if pv.get("done").and_then(|v| v.as_bool()).unwrap_or(false) {
                            if let Some(err) = pv.get("error") {
                                return Err(format!("Roblox operation failed: {}", err));
                            }
                            asset_id = pv
                                .pointer("/response/assetId")
                                .and_then(|v| v.as_str())
                                .map(|s| s.to_string());
                            break;
                        }
                    }
                }
            }
        }
    }

    let aid = asset_id.ok_or_else(|| format!("Roblox upload did not return assetId: {}", body))?;
    cache.insert(key_hash, aid.clone());
    save_cache(&cache);
    Ok(RobloxUploadResult {
        rbx_url: format!("rbxassetid://{}", aid),
        asset_id: aid,
        cached: false,
    })
}

pub fn upload_file_to_roblox(cfg: &RobloxCloudConfig, path: &Path, display_name: Option<&str>) -> Result<RobloxUploadResult, String> {
    let bytes = fs::read(path).map_err(|e| format!("Failed reading {}: {}", path.display(), e))?;
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    let fname = path.file_name().and_then(|s| s.to_str()).unwrap_or("asset.png");
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("MeshForgeAsset");
    let (asset_type, mime) = match ext.as_str() {
        "png" => ("Image", "image/png"),
        "jpg" | "jpeg" => ("Image", "image/jpeg"),
        "glb" => ("Model", "model/gltf-binary"),
        "fbx" => ("Model", "model/fbx"),
        _ => return Err(format!("Unsupported Roblox upload extension '.{}' (use .png, .jpg, .glb, .fbx)", ext)),
    };
    upload_asset_bytes(cfg, display_name.unwrap_or(stem), asset_type, fname, mime, &bytes)
}
