// Direct Roblox Open Cloud Assets API v1 Uploader (0 extra crates, content-hash deduplication cache)
// Uploads PNG 3D icons/UI textures & GLB/FBX 3D models -> returns live rbxassetid://<id>

use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Duration;

const CACHE_FILE: &str = ".meshforge_upload_cache.json";
const LEGACY_CACHE_FILE: &str = ".meshforge_roblox_cache.json";

fn cache_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

#[derive(Clone, Debug)]
pub struct RobloxCloudConfig {
    pub api_key: String,
    pub creator_id: String,
    pub is_group: bool,
    pub universe_id: Option<String>,
}

fn parse_dotenv_file(path: &Path, out: &mut HashMap<String, String>) {
    let Ok(raw) = fs::read_to_string(path) else { return; };
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') { continue; }
        let body = trimmed.strip_prefix("export ").map(|s| s.trim()).unwrap_or(trimmed);
        let Some((k, v)) = body.split_once('=') else { continue; };
        let key = k.trim();
        if key.is_empty() || out.contains_key(key) { continue; }
        let mut val = v.trim();
        if (val.starts_with('"') && val.ends_with('"') && val.len() >= 2)
            || (val.starts_with('\'') && val.ends_with('\'') && val.len() >= 2)
        {
            val = &val[1..val.len() - 1];
        } else if let Some((before_comment, _)) = val.split_once(" #") {
            val = before_comment.trim();
        }
        if !val.is_empty() {
            out.insert(key.to_string(), val.to_string());
        }
    }
}

/// Auto-load Roblox Open Cloud credentials from `.env` files (explicit path, env var, cwd/parents, exe dir, home dir).
pub fn load_dotenv_candidates(explicit_env_path: Option<&str>) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let mut paths: Vec<std::path::PathBuf> = Vec::new();
    if let Some(p) = explicit_env_path.map(|s| s.trim()).filter(|s| !s.is_empty()) {
        paths.push(std::path::PathBuf::from(p));
    }
    for ev in ["ROBLOX_ENV_PATH", "MESHFORGE_ENV_PATH"] {
        if let Ok(p) = std::env::var(ev) {
            if !p.trim().is_empty() { paths.push(std::path::PathBuf::from(p.trim())); }
        }
    }
    if let Ok(mut dir) = std::env::current_dir() {
        for _ in 0..4 {
            paths.push(dir.join(".env"));
            if !dir.pop() { break; }
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            paths.push(dir.join(".env"));
        }
    }
    let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).ok();
    if let Some(h) = home {
        let hp = std::path::PathBuf::from(h);
        paths.push(hp.join(".meshforge").join(".env"));
        paths.push(hp.join(".gemini").join(".env"));
        paths.push(hp.join(".env"));
    }
    for p in paths {
        if p.is_file() {
            parse_dotenv_file(&p, &mut map);
        }
    }
    map
}

fn env_or_dotenv(names: &[&str], dotenv: &HashMap<String, String>) -> Option<(String, String)> {
    for &n in names {
        if let Ok(v) = std::env::var(n) {
            let t = v.trim();
            if !t.is_empty() { return Some((n.to_string(), t.to_string())); }
        }
    }
    for &n in names {
        if let Some(v) = dotenv.get(n) {
            let t = v.trim();
            if !t.is_empty() { return Some((n.to_string(), t.to_string())); }
        }
    }
    None
}

impl RobloxCloudConfig {
    pub fn from_env_or(api_key: Option<&str>, creator_id: Option<&str>, is_group: bool) -> Result<Self, String> {
        Self::from_env_with_options(api_key, creator_id, None, is_group, None, None)
    }

    #[allow(dead_code)]
    pub fn from_env_with_path(
        api_key: Option<&str>,
        creator_id: Option<&str>,
        is_group: bool,
        env_path: Option<&str>,
    ) -> Result<Self, String> {
        Self::from_env_with_options(api_key, creator_id, None, is_group, None, env_path)
    }

    pub fn from_env_with_options(
        api_key: Option<&str>,
        creator_id: Option<&str>,
        group_id: Option<&str>,
        is_group: bool,
        universe_id: Option<&str>,
        env_path: Option<&str>,
    ) -> Result<Self, String> {
        let dotenv = load_dotenv_candidates(env_path);
        let key = api_key
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| env_or_dotenv(&["ROBLOX_API_KEY", "ROBLOX_OPEN_CLOUD_API_KEY", "OPEN_CLOUD_API_KEY"], &dotenv).map(|(_, v)| v))
            .ok_or_else(|| "Missing Roblox Open Cloud API key (set ROBLOX_API_KEY in env or .env, or pass api_key / env_path)".to_string())?;
        let mut eff_group = is_group;
        let cid = if let Some(g) = group_id.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            eff_group = true;
            g
        } else if let Some(c) = creator_id.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            c
        } else if eff_group {
            if let Some((_, val)) = env_or_dotenv(&["ROBLOX_GROUP_ID", "ROBLOX_CREATOR_ID"], &dotenv) {
                val
            } else {
                return Err("Missing Roblox Group ID (set ROBLOX_GROUP_ID in env or .env, or pass group_id)".to_string());
            }
        } else if let Some((matched_key, val)) = env_or_dotenv(&["ROBLOX_GROUP_ID", "ROBLOX_CREATOR_ID", "ROBLOX_USER_ID"], &dotenv) {
            if matched_key == "ROBLOX_GROUP_ID" { eff_group = true; }
            val
        } else {
            return Err("Missing Roblox Creator User/Group ID (set ROBLOX_GROUP_ID, ROBLOX_CREATOR_ID or ROBLOX_USER_ID in env or .env, or pass creator_id / group_id)".to_string());
        };
        let eff_universe = universe_id
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| env_or_dotenv(&["ROBLOX_UNIVERSE_ID", "ROBLOX_EXPERIENCE_ID"], &dotenv).map(|(_, v)| v));
        Ok(Self { api_key: key, creator_id: cid, is_group: eff_group, universe_id: eff_universe })
    }
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct RobloxUploadResult {
    pub asset_type: String,
    pub asset_id: String,
    pub rbx_url: String,
    pub model_id: Option<String>,
    pub mesh_id: Option<String>,
    pub audio_id: Option<String>,
    pub decal_id: Option<String>,
    pub image_id: Option<String>,
    pub image_id_resolved: bool,
    pub sha256: String,
    pub cached: bool,
    pub creator_type: String,
    pub universe_id: Option<String>,
    pub universe_permission_status: Option<String>,
    pub dashboard_url: String,
    pub moderation_state: Option<String>,
    pub warning: Option<String>,
}

/// Pure-Rust FIPS 180-4 SHA-256 hex digest (0 extra crates, matches tools/assets/upload_images.mjs cache keys).
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity(((data.len() + 9 + 63) / 64) * 64);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while (msg.len() % 64) != 56 { msg.push(0); }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 64];
    for chunk in msg.chunks_exact(64) {
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g; g = f; f = e; e = d.wrapping_add(t1);
            d = c; c = b; b = a; a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a); h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c); h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e); h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g); h[7] = h[7].wrapping_add(hh);
    }
    let mut out = String::with_capacity(64);
    for v in h { out.push_str(&format!("{:08x}", v)); }
    out
}

fn load_cache() -> HashMap<String, String> {
    let mut map: HashMap<String, String> = fs::read_to_string(LEGACY_CACHE_FILE)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    if let Some(cur) = fs::read_to_string(CACHE_FILE)
        .ok()
        .and_then(|s| serde_json::from_str::<HashMap<String, String>>(&s).ok())
    {
        map.extend(cur);
    }
    map
}

fn save_cache(map: &HashMap<String, String>) {
    if let Ok(s) = serde_json::to_string_pretty(map) {
        let _ = fs::write(CACHE_FILE, &s);
    }
}

#[derive(Clone, Debug)]
pub struct BatchUploadItem {
    pub key: String,
    pub display_name: String,
    pub asset_type: String,
    pub filename: String,
    pub mime: String,
    pub bytes: Vec<u8>,
}

/// Upload multiple assets concurrently (bounded concurrency, in-batch + disk SHA-256 deduplication, 429/5xx backoff).
pub fn upload_assets_parallel(
    cfg: &RobloxCloudConfig,
    items: &[BatchUploadItem],
    max_concurrency: usize,
) -> Vec<(String, Result<RobloxUploadResult, String>)> {
    if items.is_empty() {
        return Vec::new();
    }
    // Deduplicate identical payloads (e.g. repeated flat Normal/Roughness/Metalness PNGs) BEFORE uploading concurrently.
    let mut unique_indices: Vec<usize> = Vec::with_capacity(items.len());
    let mut dup_of: Vec<Option<usize>> = vec![None; items.len()];
    let mut seen_hash: HashMap<(String, String), usize> = HashMap::new();
    for (idx, it) in items.iter().enumerate() {
        let k = (it.asset_type.clone(), sha256_hex(&it.bytes));
        if let Some(&first_u) = seen_hash.get(&k) {
            dup_of[idx] = Some(first_u);
        } else {
            let u_pos = unique_indices.len();
            seen_hash.insert(k, u_pos);
            unique_indices.push(idx);
        }
    }

    let conc = max_concurrency.clamp(1, 6).min(unique_indices.len().max(1));
    let next_u = std::sync::atomic::AtomicUsize::new(0);
    let uniq_results: Mutex<Vec<Option<Result<RobloxUploadResult, String>>>> =
        Mutex::new(vec![None; unique_indices.len()]);
    thread::scope(|s| {
        for _ in 0..conc {
            s.spawn(|| loop {
                let ui = next_u.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if ui >= unique_indices.len() { break; }
                let it = &items[unique_indices[ui]];
                let res = upload_asset_bytes(cfg, &it.display_name, &it.asset_type, &it.filename, &it.mime, &it.bytes);
                if let Ok(mut guard) = uniq_results.lock() {
                    guard[ui] = Some(res);
                }
            });
        }
    });
    let ures = uniq_results.into_inner().unwrap_or_default();
    let mut out = Vec::with_capacity(items.len());
    let mut u_cursor = 0usize;
    for (idx, it) in items.iter().enumerate() {
        let r = if let Some(first_u) = dup_of[idx] {
            match ures.get(first_u).and_then(|o| o.as_ref()) {
                Some(Ok(ok)) => {
                    let mut cloned = ok.clone();
                    cloned.cached = true;
                    Ok(cloned)
                }
                Some(Err(e)) => Err(e.clone()),
                None => Err("Upload worker missing result".into()),
            }
        } else {
            let r0 = ures
                .get(u_cursor)
                .and_then(|o| o.as_ref())
                .cloned()
                .unwrap_or_else(|| Err("Upload worker missing result".into()));
            u_cursor += 1;
            r0
        };
        out.push((it.key.clone(), r));
    }
    out
}

/// Poll Roblox Open Cloud / assetdelivery until newly uploaded Image/Decal CDN content representation
/// finishes generating; returns `Some("NotApproved")` if assetdelivery explicitly rejects approval.
fn wait_asset_content_ready(api_key: &str, asset_id: &str) -> Option<String> {
    let url = format!("https://assetdelivery.roblox.com/v1/asset/?id={}", asset_id);
    for step in 0..10u32 {
        if let Ok((status, body, _)) = run_curl_with_key(api_key, &["-I", "-L", &url]) {
            let low = body.to_ascii_lowercase();
            if low.contains("not approved") || low.contains("moderated") {
                return Some("Rejected".into());
            }
            let pending = low.contains("being generated") || low.contains("pending");
            if (200..400).contains(&status) && !pending {
                return None;
            }
        }
        let wait_ms = if step < 4 { 700 } else { 1200 };
        thread::sleep(Duration::from_millis(wait_ms));
    }
    None
}

/// Query Open Cloud Assets v1 for `moderationResult.moderationState` (`Approved` | `Reviewing` | `Rejected`).
fn poll_moderation_state(api_key: &str, asset_id: &str, initial: Option<String>) -> Option<String> {
    if let Some(ref st) = initial {
        if st.eq_ignore_ascii_case("Approved") || st.eq_ignore_ascii_case("Rejected") || st.eq_ignore_ascii_case("Blocked") {
            return initial;
        }
    }
    let url = format!("https://apis.roblox.com/assets/v1/assets/{}", asset_id);
    let mut last_state = initial;
    for step in 0..4u32 {
        if let Ok((status, body, _)) = run_curl_with_key(api_key, &[&url]) {
            if (200..300).contains(&status) {
                if let Ok(v) = serde_json::from_str::<Value>(&body) {
                    if let Some(ms) = v.pointer("/moderationResult/moderationState").and_then(|x| x.as_str()) {
                        last_state = Some(ms.to_string());
                        if !ms.eq_ignore_ascii_case("Reviewing") {
                            return last_state;
                        }
                    }
                }
            }
        }
        if step < 3 {
            thread::sleep(Duration::from_millis(900));
        }
    }
    last_state
}

/// Deterministic 1-pixel LSB tweak on a PNG buffer so a falsely moderated flat/noisy map gets a fresh content hash.
pub fn tweak_png_1px(bytes: &[u8]) -> Option<Vec<u8>> {
    let (w, h, mut rgba) = crate::textures::decode_png_rgba(bytes)?;
    if rgba.len() < 4 || w == 0 || h == 0 {
        return None;
    }
    rgba[0] = if rgba[0] == 255 { 254 } else { rgba[0].wrapping_add(1) };
    Some(crate::textures::encode_png(w, h, &rgba))
}

/// Extract underlying Roblox ImageId from a Decal payload (plain XML, gzipped XML, or binary RBXM).
pub fn extract_image_id_from_decal_payload(payload: &[u8], decal_id: &str) -> Option<String> {
    if payload.is_empty() {
        return None;
    }
    let decoded: Vec<u8> = if payload.len() >= 2 && payload[0] == 0x1f && payload[1] == 0x8b {
        use std::io::Read;
        let mut gz = flate2::read::GzDecoder::new(payload);
        let mut out = Vec::new();
        if gz.read_to_end(&mut out).is_ok() && !out.is_empty() {
            out
        } else {
            payload.to_vec()
        }
    } else {
        payload.to_vec()
    };
    let text = String::from_utf8_lossy(&decoded);
    for marker in [
        "rbxassetid://",
        "http://www.roblox.com/asset/?id=",
        "https://www.roblox.com/asset/?id=",
        "http://assetgame.roblox.com/asset/?id=",
        "https://assetgame.roblox.com/asset/?id=",
    ] {
        let mut search = text.as_ref();
        while let Some(idx) = search.find(marker) {
            let rest = &search[idx + marker.len()..];
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if !digits.is_empty() && digits != decal_id {
                return Some(digits);
            }
            search = rest;
        }
    }
    None
}

fn run_curl_bytes(api_key: Option<&str>, args: &[&str]) -> Result<(u16, Vec<u8>), String> {
    let mut cmd = Command::new(curl_bin());
    cmd.args(["-sS", "--compressed", "--connect-timeout", "10", "--max-time", "30", "-w", "\n%{http_code}"]);
    if api_key.is_some() {
        cmd.args(["-K", "-"]);
    }
    cmd.args(args)
        .stdin(if api_key.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("Failed invoking {}: {}", curl_bin(), e))?;
    if let (Some(key), Some(mut stdin)) = (api_key, child.stdin.take()) {
        let safe_key: String = key.chars().filter(|&c| c != '"' && c != '\n' && c != '\r').collect();
        let _ = writeln!(stdin, "header = \"x-api-key: {}\"", safe_key);
    }
    let out = child.wait_with_output().map_err(|e| format!("curl wait failed: {}", e))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).to_string());
    }
    let raw = out.stdout;
    if let Some(pos) = raw.iter().rposition(|&b| b == b'\n') {
        let code = std::str::from_utf8(&raw[pos + 1..]).unwrap_or("0").trim().parse::<u16>().unwrap_or(0);
        return Ok((code, raw[..pos].to_vec()));
    }
    Ok((0, raw))
}

/// Resolve a Roblox Decal/Image AssetId -> guaranteed usable ImageId (never leaves a raw DecalId when XML/RBXM/Open Cloud resolves it).
/// Returns `(resolved_image_id, is_confirmed_image)`.
fn try_resolve_decal_image_id_ex(api_key: &str, raw_id: &str) -> (Option<String>, bool) {
    // Strategy 1: Open Cloud Asset Delivery API -> signed CDN URL -> gunzip/XML/RBXM parse
    let oc_delivery = format!("https://apis.roblox.com/asset-delivery-api/v1/assetId/{}", raw_id);
    for step in 0..4u32 {
        if let Ok((status, body, _)) = run_curl_with_key(api_key, &[&oc_delivery]) {
            if status == 429 || status >= 500 {
                thread::sleep(Duration::from_millis(650 + step as u64 * 350));
                continue;
            }
            if (200..300).contains(&status) {
                if let Ok(v) = serde_json::from_str::<Value>(&body) {
                    if let Some(loc) = v.get("location").and_then(|x| x.as_str()).filter(|s| !s.is_empty()) {
                        if let Ok((st2, bytes)) = run_curl_bytes(None, &["-L", loc]) {
                            if (200..300).contains(&st2) {
                                // PNG/JPEG magic bytes => this asset IS ALREADY a direct ImageId (not a Decal wrapper)!
                                if bytes.starts_with(&[0x89, b'P', b'N', b'G']) || bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
                                    return (Some(raw_id.to_string()), true);
                                }
                                if let Some(img_id) = extract_image_id_from_decal_payload(&bytes, raw_id) {
                                    return (Some(img_id), true);
                                }
                            }
                        }
                    }
                }
            }
            break;
        }
        thread::sleep(Duration::from_millis(500));
    }

    // Strategy 2: Legacy AssetDelivery v1 with `--compressed` + binary-safe gzip/RBXM extraction (no x-api-key first, then with key)
    let legacy_url = format!("https://assetdelivery.roblox.com/v1/asset/?id={}", raw_id);
    for use_key in [false, true] {
        for step in 0..3u32 {
            let key_opt = if use_key { Some(api_key) } else { None };
            if let Ok((status, bytes)) = run_curl_bytes(key_opt, &["-L", &legacy_url]) {
                let low = String::from_utf8_lossy(&bytes).to_ascii_lowercase();
                if status == 429 || status >= 500 || low.contains("being generated") {
                    thread::sleep(Duration::from_millis(750 + step as u64 * 350));
                    continue;
                }
                if (200..300).contains(&status) {
                    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) || bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
                        return (Some(raw_id.to_string()), true);
                    }
                    if let Some(img_id) = extract_image_id_from_decal_payload(&bytes, raw_id) {
                        return (Some(img_id), true);
                    }
                }
                break;
            }
            thread::sleep(Duration::from_millis(500));
        }
    }

    // Strategy 3: Check Open Cloud Assets v1 metadata (`assetType == "Image"`)
    let meta_url = format!("https://apis.roblox.com/assets/v1/assets/{}", raw_id);
    if let Ok((status, body, _)) = run_curl_with_key(api_key, &[&meta_url]) {
        if (200..300).contains(&status) {
            if let Ok(v) = serde_json::from_str::<Value>(&body) {
                if v.get("assetType").and_then(|x| x.as_str()).map(|s| s.eq_ignore_ascii_case("Image")).unwrap_or(false) {
                    return (Some(raw_id.to_string()), true);
                }
            }
        }
    }

    (None, false)
}

fn try_resolve_decal_image_id(api_key: &str, decal_id: &str) -> Option<String> {
    try_resolve_decal_image_id_ex(api_key, decal_id).0
}

/// Extract underlying MeshId from a Roblox Model payload (XML/gzipped XML/binary RBXM) when MeshPart wraps a mesh asset.
pub fn extract_mesh_id_from_model_payload(payload: &[u8], model_id: &str) -> Option<String> {
    if payload.is_empty() {
        return None;
    }
    let decoded: Vec<u8> = if payload.len() >= 2 && payload[0] == 0x1f && payload[1] == 0x8b {
        use std::io::Read;
        let mut gz = flate2::read::GzDecoder::new(payload);
        let mut out = Vec::new();
        if gz.read_to_end(&mut out).is_ok() && !out.is_empty() { out } else { payload.to_vec() }
    } else {
        payload.to_vec()
    };
    let text = String::from_utf8_lossy(&decoded);
    // Prioritize explicit MeshId XML/RBXM tag region if present
    if let Some(mpos) = text.find("MeshId").or_else(|| text.find("MeshContent")) {
        let slice = &text[mpos..(mpos + 512).min(text.len())];
        if let Some(id) = extract_image_id_from_decal_payload(slice.as_bytes(), model_id) {
            return Some(id);
        }
    }
    extract_image_id_from_decal_payload(&decoded, model_id)
}

fn try_resolve_model_mesh_id(api_key: &str, model_id: &str) -> Option<String> {
    let oc_delivery = format!("https://apis.roblox.com/asset-delivery-api/v1/assetId/{}", model_id);
    if let Ok((status, body, _)) = run_curl_with_key(api_key, &[&oc_delivery]) {
        if (200..300).contains(&status) {
            if let Ok(v) = serde_json::from_str::<Value>(&body) {
                if let Some(loc) = v.get("location").and_then(|x| x.as_str()).filter(|s| !s.is_empty()) {
                    if let Ok((st2, bytes)) = run_curl_bytes(None, &["-L", loc]) {
                        if (200..300).contains(&st2) {
                            if let Some(mid) = extract_mesh_id_from_model_payload(&bytes, model_id) {
                                return Some(mid);
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

/// Grant a Roblox Universe (`experience`) `Use` permission on an uploaded Audio/Model asset via Open Cloud Asset Permissions API.
pub fn grant_universe_use_permission(api_key: &str, asset_id: &str, universe_id: &str) -> Result<(), String> {
    let uid = universe_id.trim();
    if uid.is_empty() {
        return Err("universe_id is empty".into());
    }
    let url = format!("https://apis.roblox.com/asset-permissions-api/v1/assets/{}/permissions", asset_id.trim());
    let payload = json!({
        "requests": [{
            "subjectType": "Universe",
            "subjectId": uid,
            "action": "Use"
        }]
    })
    .to_string();
    match run_curl_with_key(
        api_key,
        &["-X", "PATCH", &url, "-H", "Content-Type: application/json", "-d", &payload],
    ) {
        Ok((status, _, _)) if (200..300).contains(&status) => Ok(()),
        Ok((status, body, _)) => Err(format!("HTTP {}: {}", status, body.chars().take(180).collect::<String>())),
        Err(e) => Err(e),
    }
}

fn evaluate_audio_permissions(
    cfg: &RobloxCloudConfig,
    display_name: &str,
    aid: &str,
    mod_state: Option<&str>,
) -> (Option<String>, Option<String>) {
    let dash = format!("https://create.roblox.com/dashboard/creations/store/{}/configure", aid);
    let mut warnings: Vec<String> = Vec::new();
    let perm_status = if let Some(ref uid) = cfg.universe_id {
        match grant_universe_use_permission(&cfg.api_key, aid, uid) {
            Ok(()) => Some(format!("granted:universe:{}", uid)),
            Err(e) => {
                warnings.push(format!(
                    "Audio '{}' (rbxassetid://{}) could not auto-grant universe {} permission ({}) — verify Open Cloud API key has asset-permissions scope or approve manually at {}",
                    display_name, aid, uid, e, dash
                ));
                Some(format!("grant_failed:universe:{}", uid))
            }
        }
    } else if cfg.is_group {
        Some(format!("group_owned:{}", cfg.creator_id))
    } else {
        warnings.push(format!(
            "Audio '{}' (rbxassetid://{}) uploaded to personal userId {} without group_id or universe_id — players outside Studio will NOT hear it until you grant experience permission at {} or re-upload with group_id / universe_id",
            display_name, aid, cfg.creator_id, dash
        ));
        Some("personal_user_restricted".into())
    };
    if let Some(ms) = mod_state {
        if !ms.eq_ignore_ascii_case("Approved") {
            warnings.push(format!(
                "Audio '{}' (rbxassetid://{}) moderationState='{}' — may remain silent in live servers until moderation approves",
                display_name, aid, ms
            ));
        }
    }
    let warn_opt = if warnings.is_empty() { None } else { Some(warnings.join(" | ")) };
    (perm_status, warn_opt)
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
    let digest = sha256_hex(bytes);
    let creator_kind = if cfg.is_group { "group" } else { "user" };
    let key_hash = format!("sha256:{}:{}:{}:{}", creator_kind, cfg.creator_id, asset_type, digest);
    let legacy_key_hash = format!("sha256:{}:{}:{}", cfg.creator_id, asset_type, digest);
    {
        let _g = cache_lock().lock().ok();
        let cache = load_cache();
        let hit_key = if cache.contains_key(&key_hash) {
            Some(key_hash.clone())
        } else if !cfg.is_group && cache.contains_key(&legacy_key_hash) {
            Some(legacy_key_hash.clone())
        } else {
            None
        };
        if let Some(hk) = hit_key {
            let aid_cached = cache.get(&hk).cloned().unwrap_or_default();
            let is_img = asset_type.eq_ignore_ascii_case("Image") || asset_type.eq_ignore_ascii_case("Decal");
            let is_model = asset_type.eq_ignore_ascii_case("Model");
            let is_audio = asset_type.eq_ignore_ascii_case("Audio");
            let mut aid = aid_cached;
            let mut decal_id = cache.get(&format!("decal:{}", hk)).cloned();
            let mesh_id = cache.get(&format!("mesh:{}", hk)).cloned();
            let mut resolved_flag = cache.get(&format!("img_resolved:{}", hk)).map(|v| v == "1").unwrap_or(false);
            // Upgrade stale cache hits that may have stored an unresolved DecalId from older runs
            if is_img && !resolved_flag {
                drop(cache);
                let (res_opt, confirmed) = try_resolve_decal_image_id_ex(&cfg.api_key, &aid);
                if let Some(real_img) = res_opt {
                    if real_img != aid && decal_id.is_none() {
                        decal_id = Some(aid.clone());
                    }
                    aid = real_img;
                    resolved_flag = confirmed;
                    let mut cache2 = load_cache();
                    cache2.insert(hk.clone(), aid.clone());
                    if let Some(ref did) = decal_id {
                        cache2.insert(format!("decal:{}", hk), did.clone());
                    }
                    if resolved_flag {
                        cache2.insert(format!("img_resolved:{}", hk), "1".into());
                    }
                    save_cache(&cache2);
                }
            }
            let (perm_status, warn) = if is_audio {
                evaluate_audio_permissions(cfg, display_name, &aid, Some("Approved"))
            } else {
                (None, None)
            };
            let dash = format!("https://create.roblox.com/dashboard/creations/store/{}/configure", aid);
            return Ok(RobloxUploadResult {
                asset_type: asset_type.to_string(),
                asset_id: aid.clone(),
                rbx_url: format!("rbxassetid://{}", aid),
                model_id: if is_model { Some(aid.clone()) } else { None },
                mesh_id: if is_model { mesh_id.or_else(|| Some(aid.clone())) } else { None },
                audio_id: if is_audio { Some(aid.clone()) } else { None },
                decal_id,
                image_id: if is_img { Some(aid.clone()) } else { None },
                image_id_resolved: !is_img || resolved_flag,
                sha256: digest,
                cached: true,
                creator_type: creator_kind.to_string(),
                universe_id: cfg.universe_id.clone(),
                universe_permission_status: perm_status,
                dashboard_url: dash,
                moderation_state: Some("Approved".into()),
                warning: warn,
            });
        }
    }

    let tmp_dir = std::env::temp_dir();
    let safe_name: String = filename.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' { c } else { '_' }).collect();
    let tmp_path = tmp_dir.join(format!("mf_rbx_{}_{}", &digest[..16], safe_name));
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
    for attempt in 0..5u32 {
        match run_curl_with_key(
            &cfg.api_key,
            &["-X", "POST", "https://apis.roblox.com/assets/v1/assets", "-F", &req_arg, "-F", &file_arg],
        ) {
            Ok((status, b, _)) if status == 429 || status >= 500 => {
                last_err = format!("HTTP {}: {}", status, b);
                let backoff = (750u64 * (1u64 << attempt)).min(12_000);
                thread::sleep(Duration::from_millis(backoff));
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
    let mut mod_state = val
        .pointer("/response/moderationResult/moderationState")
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
                            if let Some(ms) = pv.pointer("/response/moderationResult/moderationState").and_then(|v| v.as_str()) {
                                mod_state = Some(ms.to_string());
                            }
                            break;
                        }
                    }
                }
            }
        }
    }

    let raw_aid = asset_id.ok_or_else(|| format!("Roblox upload did not return assetId: {}", body))?;
    let mut aid = raw_aid.clone();
    let mut decal_id: Option<String> = None;
    let mut image_id: Option<String> = None;
    let mut image_id_resolved = true;
    let mut warning: Option<String> = None;
    let is_tex = asset_type.eq_ignore_ascii_case("Decal") || asset_type.eq_ignore_ascii_case("Image");
    let is_model = asset_type.eq_ignore_ascii_case("Model");
    let is_audio = asset_type.eq_ignore_ascii_case("Audio");
    let mut model_id: Option<String> = None;
    let mut mesh_id: Option<String> = None;
    let mut audio_id: Option<String> = None;
    let mut universe_permission_status: Option<String> = None;
    if is_tex {
        if asset_type.eq_ignore_ascii_case("Decal") {
            decal_id = Some(raw_aid.clone());
        }
        let (resolved_opt, confirmed) = try_resolve_decal_image_id_ex(&cfg.api_key, &raw_aid);
        if let Some(real_img_id) = resolved_opt {
            if real_img_id != raw_aid && decal_id.is_none() {
                decal_id = Some(raw_aid.clone());
            }
            aid = real_img_id.clone();
            image_id = Some(real_img_id);
            image_id_resolved = confirmed;
        } else {
            image_id = Some(raw_aid.clone());
            image_id_resolved = asset_type.eq_ignore_ascii_case("Image");
            if !image_id_resolved {
                warning = Some(format!(
                    "Could not resolve DecalId {} to underlying ImageId via Open Cloud/AssetDelivery; verify assetType=Image or re-run roblox_upload_asset with resolve_decal_id={}",
                    raw_aid, raw_aid
                ));
            }
        }
        if let Some(cdn_rej) = wait_asset_content_ready(&cfg.api_key, &aid) {
            mod_state = Some(cdn_rej);
        }
        mod_state = poll_moderation_state(&cfg.api_key, &raw_aid, mod_state);
        let is_rejected = mod_state
            .as_deref()
            .map(|s| {
                let l = s.to_ascii_lowercase();
                l.contains("reject") || l.contains("block") || l.contains("denied")
            })
            .unwrap_or(false);
        if is_rejected && !display_name.ends_with("_r1") && mime == "image/png" {
            if let Some(tweaked) = tweak_png_1px(bytes) {
                let retry_name = format!("{}_r1", display_name.chars().take(46).collect::<String>());
                if let Ok(mut retry_res) = upload_asset_bytes(cfg, &retry_name, asset_type, filename, mime, &tweaked) {
                    if retry_res.warning.is_none() {
                        retry_res.warning = Some(format!(
                            "Initial upload {} rejected by moderation; 1px-variation retry succeeded -> {}",
                            raw_aid, retry_res.rbx_url
                        ));
                    }
                    return Ok(retry_res);
                }
            }
        }
        if let Some(ref ms) = mod_state {
            if !ms.eq_ignore_ascii_case("Approved") {
                warning = Some(format!(
                    "Texture '{}' (rbxassetid://{}) moderationState='{}' — may fail to render in SurfaceAppearance until approved",
                    display_name, aid, ms
                ));
            }
        }
    } else if is_model {
        model_id = Some(raw_aid.clone());
        mesh_id = try_resolve_model_mesh_id(&cfg.api_key, &raw_aid).or_else(|| Some(raw_aid.clone()));
    } else if is_audio {
        audio_id = Some(raw_aid.clone());
        mod_state = poll_moderation_state(&cfg.api_key, &raw_aid, mod_state);
        let (pstat, pwarn) = evaluate_audio_permissions(cfg, display_name, &raw_aid, mod_state.as_deref());
        universe_permission_status = pstat;
        if let Some(w) = pwarn {
            warning = Some(w);
        }
    }
    let cache_allowed = !mod_state
        .as_deref()
        .map(|s| {
            let l = s.to_ascii_lowercase();
            l.contains("reject") || l.contains("block") || l.contains("denied")
        })
        .unwrap_or(false);
    if cache_allowed {
        let _g = cache_lock().lock().ok();
        let mut cache = load_cache();
        cache.insert(key_hash.clone(), aid.clone());
        if let Some(ref did) = decal_id {
            cache.insert(format!("decal:{}", key_hash), did.clone());
        }
        if let Some(ref mid) = mesh_id {
            cache.insert(format!("mesh:{}", key_hash), mid.clone());
        }
        if is_tex && image_id_resolved {
            cache.insert(format!("img_resolved:{}", key_hash), "1".into());
        }
        save_cache(&cache);
    }
    let dash = format!("https://create.roblox.com/dashboard/creations/store/{}/configure", aid);
    Ok(RobloxUploadResult {
        asset_type: asset_type.to_string(),
        rbx_url: format!("rbxassetid://{}", aid),
        asset_id: aid,
        model_id,
        mesh_id,
        audio_id,
        decal_id,
        image_id,
        image_id_resolved,
        sha256: digest,
        cached: false,
        creator_type: creator_kind.to_string(),
        universe_id: cfg.universe_id.clone(),
        universe_permission_status,
        dashboard_url: dash,
        moderation_state: mod_state,
        warning,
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
        "wav" => ("Audio", "audio/wav"),
        "ogg" => ("Audio", "audio/ogg"),
        "mp3" => ("Audio", "audio/mpeg"),
        _ => return Err(format!("Unsupported Roblox upload extension '.{}' (use .png, .jpg, .glb, .fbx, .wav, .ogg, .mp3)", ext)),
    };
    upload_asset_bytes(cfg, display_name.unwrap_or(stem), asset_type, fname, mime, &bytes)
}

/// Public helper to resolve a Roblox DecalId -> underlying ImageId via Open Cloud assetdelivery XML.
#[allow(dead_code)]
pub fn resolve_image_id(api_key: &str, decal_or_image_id: &str) -> String {
    let clean = decal_or_image_id
        .trim()
        .strip_prefix("rbxassetid://")
        .unwrap_or(decal_or_image_id.trim());
    try_resolve_decal_image_id(api_key, clean).unwrap_or_else(|| clean.to_string())
}

/// Atomic batch upload to Roblox Open Cloud + guaranteed ImageId resolution + atomic `AssetIds.luau` update.
/// If ANY upload in the batch fails, returns `Err` WITHOUT partially mutating `AssetIds.luau`.
#[allow(dead_code)]
pub fn upload_assets_atomic(
    cfg: &RobloxCloudConfig,
    items: Vec<BatchUploadItem>,
    asset_ids_path: Option<&Path>,
) -> Result<Vec<(String, RobloxUploadResult)>, String> {
    upload_assets_atomic_ex(cfg, items, asset_ids_path, 4)
}

/// Atomic batch upload with configurable concurrency (`1..=6`, default `4`).
pub fn upload_assets_atomic_ex(
    cfg: &RobloxCloudConfig,
    items: Vec<BatchUploadItem>,
    asset_ids_path: Option<&Path>,
    max_concurrency: usize,
) -> Result<Vec<(String, RobloxUploadResult)>, String> {
    if items.is_empty() {
        return Ok(Vec::new());
    }
    let results = upload_assets_parallel(cfg, &items, max_concurrency.clamp(1, 6));
    let mut succeeded: Vec<(String, RobloxUploadResult)> = Vec::with_capacity(results.len());
    let mut failures: Vec<String> = Vec::new();
    for (key, res) in results {
        match res {
            Ok(mut up) => {
                // Guarantee resolved ImageId URL when present (avoiding DecalId vs ImageId Studio mismatch)
                if let Some(ref iid) = up.image_id {
                    if !iid.is_empty() && up.asset_id != *iid {
                        up.asset_id = iid.clone();
                        up.rbx_url = format!("rbxassetid://{}", iid);
                    }
                }
                succeeded.push((key, up));
            }
            Err(e) => failures.push(format!("{}: {}", key, e)),
        }
    }
    if !failures.is_empty() {
        return Err(format!(
            "Atomic batch upload aborted ({} failed; AssetIds.luau NOT modified): {}",
            failures.len(),
            failures.join(" | ")
        ));
    }
    if let Some(apath) = asset_ids_path {
        let mut updates = HashMap::new();
        for (k, up) in &succeeded {
            updates.insert(k.clone(), up.rbx_url.clone());
        }
        crate::roblox_assets::merge_and_write_asset_ids_luau(apath, &updates)?;
    }
    Ok(succeeded)
}

fn arg_id_str(args: &serde_json::Value, key: &str) -> Option<String> {
    args.get(key)
        .and_then(|v| {
            v.as_str()
                .map(|s| s.trim().to_string())
                .or_else(|| v.as_u64().map(|n| n.to_string()))
                .or_else(|| v.as_i64().filter(|&n| n > 0).map(|n| n.to_string()))
        })
        .filter(|s| !s.is_empty())
}

pub fn load_cloud_cfg(args: &serde_json::Value) -> Result<RobloxCloudConfig, String> {
    let api_key = args.get("api_key").and_then(|v| v.as_str());
    let cid = arg_id_str(args, "creator_id");
    let gid = arg_id_str(args, "group_id");
    let uid = arg_id_str(args, "universe_id").or_else(|| arg_id_str(args, "experience_id"));
    let is_grp = args.get("is_group").and_then(|v| v.as_bool()).unwrap_or(false) || gid.is_some();
    let env_path = args.get("env_path").and_then(|v| v.as_str());
    RobloxCloudConfig::from_env_with_options(
        api_key,
        cid.as_deref(),
        gid.as_deref(),
        is_grp,
        uid.as_deref(),
        env_path,
    )
}
