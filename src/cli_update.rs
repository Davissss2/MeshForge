// Zero-dependency Self-Updater & Non-Blocking Background Auto-Update Engine for MeshForge.
//
// - Resolves latest GitHub Release tag via HTTP redirect (zero 60 req/hr API rate-limit).
// - Verifies downloaded binaries cryptographically with pure-Rust FIPS 180-4 SHA-256 against SHA256SUMS.txt.
// - Atomically self-replaces the binary on Windows (.old rename-swap) and Linux/macOS (temp + rename).
// - Background mode spawns detached at most once per 12h for installed binaries (never in dev target/ or CI).

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

const DEFAULT_REPO: &str = "Davissss2/MeshForge";
const CHECK_INTERVAL_SECS: u64 = 12 * 3600; // 12 hours

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UpdateState {
    #[serde(default = "default_policy")]
    pub policy: String, // "auto" | "notify" | "off"
    #[serde(default)]
    pub last_check_epoch: u64,
    #[serde(default)]
    pub latest_version: Option<String>,
    #[serde(default)]
    pub last_updated_from: Option<String>,
    #[serde(default)]
    pub last_error: Option<String>,
}

fn default_policy() -> String {
    "auto".to_string()
}

impl Default for UpdateState {
    fn default() -> Self {
        Self {
            policy: default_policy(),
            last_check_epoch: 0,
            latest_version: None,
            last_updated_from: None,
            last_error: None,
        }
    }
}

/// Pure-Rust FIPS 180-4 SHA-256 (zero external crate deps).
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
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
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
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        let delta = [a, b, c, d, e, f, g, hh];
        for i in 0..8 {
            h[i] = h[i].wrapping_add(delta[i]);
        }
    }
    let mut out = String::with_capacity(64);
    for word in h {
        out.push_str(&format!("{:08x}", word));
    }
    out
}

/// Parse a semver string like `"v0.5.2"` or `"0.5.1-rc1"` into `(major, minor, patch, is_stable)`.
pub fn parse_semver(raw: &str) -> Option<(u32, u32, u32, bool)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let (core, pre) = match trimmed.split_once(['-', '+']) {
        Some((c, rest)) => (c, !rest.is_empty()),
        None => (trimmed, false),
    };
    let mut parts = core.split('.');
    let maj = parts.next()?.parse::<u32>().ok()?;
    let min = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    let pat = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    Some((maj, min, pat, !pre))
}

/// Returns true iff `candidate` is strictly newer than `current`.
pub fn is_newer_version(candidate: &str, current: &str) -> bool {
    match (parse_semver(candidate), parse_semver(current)) {
        (Some(c), Some(cur)) => c > cur,
        _ => false,
    }
}

pub fn platform_asset_name() -> Option<&'static str> {
    match (env::consts::OS, env::consts::ARCH) {
        ("windows", "x86_64") => Some("meshforge-windows-x64.exe"),
        ("linux", "x86_64") => Some("meshforge-linux-x64"),
        ("macos", "aarch64") => Some("meshforge-macos-arm64"),
        _ => None,
    }
}

pub fn parse_sha256sum_for_asset(sums_text: &str, asset_name: &str) -> Option<String> {
    for line in sums_text.lines() {
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else { continue };
        let Some(name) = parts.next() else { continue };
        let clean_name = name.trim_start_matches('*');
        if clean_name == asset_name && hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn update_repo() -> String {
    env::var("MESHFORGE_UPDATE_REPO")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_REPO.to_string())
}

pub fn state_file_path() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(la) = env::var_os("LOCALAPPDATA") {
            return PathBuf::from(la).join("MeshForge").join("update_state.json");
        }
    }
    if let Some(home) = env::var_os("HOME").or_else(|| env::var_os("USERPROFILE")) {
        return PathBuf::from(home)
            .join(".config")
            .join("meshforge")
            .join("update_state.json");
    }
    env::temp_dir().join("meshforge_update_state.json")
}

pub fn load_update_state() -> UpdateState {
    let path = state_file_path();
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<UpdateState>(&s).ok())
        .unwrap_or_default()
}

fn save_update_state(state: &UpdateState) {
    let path = state_file_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(state) {
        let _ = fs::write(&path, text);
    }
}

fn is_dev_or_ci_binary(exe: &Path) -> bool {
    if env::var("MESHFORGE_NO_AUTO_UPDATE").ok().as_deref() == Some("1") {
        return true;
    }
    if env::var("CI").is_ok() || env::var("GITHUB_ACTIONS").is_ok() {
        return true;
    }
    let norm = exe.to_string_lossy().replace('\\', "/").to_ascii_lowercase();
    norm.contains("/target/debug/")
        || norm.contains("/target/release/")
        || norm.contains("/target/dist/")
        || norm.contains("/target/tiny/")
}

fn curl_bin() -> &'static str {
    if cfg!(windows) { "curl.exe" } else { "curl" }
}

fn extract_tag_from_url(url: &str) -> Option<String> {
    let (_, tail) = url.rsplit_once("/releases/tag/")?;
    let tag = tail.trim().trim_end_matches('/').split(['?', '#']).next()?;
    if tag.is_empty() { None } else { Some(tag.to_string()) }
}

/// Resolve latest GitHub release tag via HTTP redirect (zero API rate-limit), with API fallback.
pub fn fetch_latest_tag(repo: &str) -> Result<String, String> {
    let latest_url = format!("https://github.com/{}/releases/latest", repo);
    let dev_null = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let out = Command::new(curl_bin())
        .args([
            "-fsSL",
            "--max-time",
            "8",
            "-o",
            dev_null,
            "-w",
            "%{url_effective}",
            &latest_url,
        ])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("failed invoking {}: {}", curl_bin(), e))?;
    if out.status.success() {
        let eff_url = String::from_utf8_lossy(&out.stdout);
        if let Some(tag) = extract_tag_from_url(&eff_url) {
            return Ok(tag);
        }
    }

    // Fallback: GitHub API JSON
    let api_url = format!("https://api.github.com/repos/{}/releases/latest", repo);
    let api_out = Command::new(curl_bin())
        .args([
            "-fsSL",
            "--max-time",
            "8",
            "-H",
            "User-Agent: MeshForge-Updater",
            &api_url,
        ])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("failed invoking {}: {}", curl_bin(), e))?;
    if !api_out.status.success() {
        let err = String::from_utf8_lossy(&api_out.stderr);
        return Err(format!("could not query latest release: {}", err.trim()));
    }
    let val: Value = serde_json::from_slice(&api_out.stdout)
        .map_err(|e| format!("invalid GitHub release JSON: {}", e))?;
    val.get("tag_name")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| "tag_name missing in GitHub release JSON".to_string())
}

fn download_bytes(url: &str, timeout_secs: &str) -> Result<Vec<u8>, String> {
    let out = Command::new(curl_bin())
        .args(["-fsSL", "--max-time", timeout_secs, url])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("failed invoking {}: {}", curl_bin(), e))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("download failed ({}): {}", url, err.trim()));
    }
    Ok(out.stdout)
}

fn atomic_replace_binary(target: &Path, new_bytes: &[u8]) -> Result<(), String> {
    let parent = target.parent().ok_or("cannot determine executable directory")?;
    let fname = target
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("meshforge");
    let staged = parent.join(format!("{}.new", fname));
    fs::write(&staged, new_bytes).map_err(|e| format!("write {}: {}", staged.display(), e))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&staged, fs::Permissions::from_mode(0o755));
        fs::rename(&staged, target).map_err(|e| {
            let _ = fs::remove_file(&staged);
            format!("rename {} -> {}: {}", staged.display(), target.display(), e)
        })?;
    }

    #[cfg(windows)]
    {
        let backup = parent.join(format!("{}.old", fname));
        let _ = fs::remove_file(&backup);
        if target.exists() {
            fs::rename(target, &backup).map_err(|e| {
                let _ = fs::remove_file(&staged);
                format!("backup {} -> {}: {}", target.display(), backup.display(), e)
            })?;
        }
        if let Err(e) = fs::rename(&staged, target) {
            let _ = fs::rename(&backup, target);
            let _ = fs::remove_file(&staged);
            return Err(format!("install {} -> {}: {}", staged.display(), target.display(), e));
        }
    }

    Ok(())
}

/// Clean up leftover `<exe>.old` created during a previous Windows self-update (<0.1ms).
pub fn cleanup_old_binary() {
    #[cfg(windows)]
    if let Ok(exe) = env::current_exe() {
        if let (Some(parent), Some(fname)) = (exe.parent(), exe.file_name().and_then(|s| s.to_str())) {
            let old = parent.join(format!("{}.old", fname));
            if old.exists() {
                let _ = fs::remove_file(&old);
            }
        }
    }
}

/// Called once near startup of CLI & MCP: cleans `.old`, optionally prints cached notify notice,
/// and spawns a detached background updater at most once per 12h (zero startup latency).
pub fn maybe_trigger_auto_update(cmd: &str) {
    cleanup_old_binary();
    if matches!(cmd, "update" | "self-update" | "-h" | "--help" | "help" | "-V" | "--version" | "version") {
        return;
    }
    let Ok(exe) = env::current_exe() else { return };
    if is_dev_or_ci_binary(&exe) {
        return;
    }

    let state = load_update_state();
    let policy = state.policy.to_ascii_lowercase();
    if policy == "off" {
        return;
    }

    let cur = env!("CARGO_PKG_VERSION");
    let is_mcp = cmd == "mcp";
    if !is_mcp && policy == "notify" {
        if let Some(ref latest) = state.latest_version {
            if is_newer_version(latest, cur) {
                eprintln!(
                    "[MeshForge] Update available: v{} -> {} (run `meshforge update`)",
                    cur, latest
                );
            }
        }
    }

    let now = now_epoch();
    if now.saturating_sub(state.last_check_epoch) < CHECK_INTERVAL_SECS {
        return;
    }

    // Stamp last_check_epoch immediately so parallel CLI/MCP bursts only spawn 1 background worker
    let mut stamped = state;
    stamped.last_check_epoch = now;
    save_update_state(&stamped);

    let mut child = Command::new(&exe);
    child
        .args(["update", "--background"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        child.creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS);
    }
    let _ = child.spawn();
}

pub fn doctor_update_status_json() -> Value {
    let state = load_update_state();
    let cur = env!("CARGO_PKG_VERSION");
    let update_available = state
        .latest_version
        .as_deref()
        .map(|l| is_newer_version(l, cur))
        .unwrap_or(false);
    json!({
        "policy": state.policy,
        "current_version": cur,
        "latest_version": state.latest_version,
        "update_available": update_available,
        "last_check_epoch": state.last_check_epoch,
        "state_file": state_file_path().display().to_string(),
        "disabled_by_env": env::var("MESHFORGE_NO_AUTO_UPDATE").ok().as_deref() == Some("1")
    })
}

fn perform_update(
    target_tag_override: Option<&str>,
    check_only: bool,
    force: bool,
    background: bool,
) -> Result<Value, String> {
    let repo = update_repo();
    let cur_ver = env!("CARGO_PKG_VERSION");
    let mut state = load_update_state();
    let latest_tag = match target_tag_override {
        Some(t) => t.to_string(),
        None => fetch_latest_tag(&repo)?,
    };

    state.last_check_epoch = now_epoch();
    state.latest_version = Some(latest_tag.clone());
    state.last_error = None;

    let newer = is_newer_version(&latest_tag, cur_ver);
    if check_only || (!newer && !force && target_tag_override.is_none()) {
        save_update_state(&state);
        return Ok(json!({
            "ok": true,
            "updated": false,
            "current_version": cur_ver,
            "latest_version": latest_tag,
            "update_available": newer,
            "policy": state.policy
        }));
    }

    if background && state.policy.eq_ignore_ascii_case("notify") {
        save_update_state(&state);
        return Ok(json!({
            "ok": true,
            "updated": false,
            "notified": true,
            "current_version": cur_ver,
            "latest_version": latest_tag,
            "update_available": newer,
            "policy": state.policy
        }));
    }

    let asset = platform_asset_name().ok_or_else(|| {
        format!(
            "No prebuilt binary for {}-{}. Update from source via: cargo install --git https://github.com/{}",
            env::consts::OS,
            env::consts::ARCH,
            repo
        )
    })?;

    let base_url = format!("https://github.com/{}/releases/download/{}", repo, latest_tag);
    let sums_bytes = download_bytes(&format!("{}/SHA256SUMS.txt", base_url), "15")?;
    let sums_text = String::from_utf8_lossy(&sums_bytes);
    let expected_hash = parse_sha256sum_for_asset(&sums_text, asset)
        .ok_or_else(|| format!("SHA256SUMS.txt does not list checksum for {}", asset))?;

    let bin_bytes = download_bytes(&format!("{}/{}", base_url, asset), "120")?;
    let actual_hash = sha256_hex(&bin_bytes);
    if actual_hash != expected_hash {
        return Err(format!(
            "SHA-256 verification failed for {}! expected {}, got {}",
            asset, expected_hash, actual_hash
        ));
    }

    let exe = env::current_exe().map_err(|e| format!("current_exe error: {}", e))?;
    atomic_replace_binary(&exe, &bin_bytes)?;

    state.last_updated_from = Some(cur_ver.to_string());
    save_update_state(&state);

    Ok(json!({
        "ok": true,
        "updated": true,
        "previous_version": cur_ver,
        "installed_version": latest_tag,
        "asset": asset,
        "sha256": actual_hash,
        "binary": exe.display().to_string(),
        "policy": state.policy
    }))
}

pub fn run_update_cli(args: &[String]) -> Result<(), String> {
    let mut check_only = false;
    let mut force = false;
    let mut as_json = false;
    let mut background = false;
    let mut version_override: Option<String> = None;
    let mut set_policy: Option<String> = None;

    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                println!(
                    "Usage: meshforge update [--check] [--force] [--version vX.Y.Z] [--auto on|off|notify] [--json]\n\n\
                     Downloads the latest verified MeshForge release from GitHub (SHA-256 checked via SHA256SUMS.txt)\n\
                     and atomically updates this binary in place.\n\n\
                     Auto-update policy (saved per-user, runs silently in background max once per 12h):\n\
                       --auto on|auto   Download & apply verified updates automatically in background (default)\n\
                       --auto notify    Check in background and print 1-line stderr reminder when outdated\n\
                       --auto off       Disable automatic background checks (or set MESHFORGE_NO_AUTO_UPDATE=1)"
                );
                return Ok(());
            }
            "--check" | "-c" => check_only = true,
            "--force" | "-f" => force = true,
            "--json" | "-j" => as_json = true,
            "--background" => background = true,
            "--version" | "-v" => {
                i += 1;
                version_override = args.get(i).cloned();
            }
            "--auto" => {
                i += 1;
                if let Some(p) = args.get(i) {
                    let norm = match p.trim().to_ascii_lowercase().as_str() {
                        "on" | "auto" | "1" | "true" => "auto",
                        "notify" | "check" => "notify",
                        "off" | "0" | "false" => "off",
                        other => return Err(format!("invalid --auto mode '{}' (use on|notify|off)", other)),
                    };
                    set_policy = Some(norm.to_string());
                }
            }
            other => return Err(format!("unknown update flag '{}' (run `meshforge update --help`)", other)),
        }
        i += 1;
    }

    if let Some(policy) = set_policy {
        let mut st = load_update_state();
        st.policy = policy.clone();
        save_update_state(&st);
        if as_json {
            println!("{}", serde_json::to_string_pretty(&json!({ "ok": true, "policy": policy })).unwrap_or_default());
        } else {
            println!("MeshForge auto-update policy set to: {}", policy);
        }
        if !check_only && !force && version_override.is_none() {
            return Ok(());
        }
    }

    match perform_update(version_override.as_deref(), check_only, force, background) {
        Ok(rep) => {
            if background {
                return Ok(());
            }
            if as_json {
                println!("{}", serde_json::to_string_pretty(&rep).unwrap_or_default());
            } else if rep["updated"].as_bool().unwrap_or(false) {
                println!(
                    "Updated MeshForge v{} -> {} (SHA-256 verified: {})",
                    rep["previous_version"].as_str().unwrap_or("?"),
                    rep["installed_version"].as_str().unwrap_or("?"),
                    rep["sha256"].as_str().unwrap_or("?")
                );
            } else if rep["update_available"].as_bool().unwrap_or(false) {
                println!(
                    "Update available: v{} -> {} (run `meshforge update` to install)",
                    rep["current_version"].as_str().unwrap_or("?"),
                    rep["latest_version"].as_str().unwrap_or("?")
                );
            } else {
                println!(
                    "MeshForge v{} is up to date (latest: {}, auto-update: {}).",
                    rep["current_version"].as_str().unwrap_or("?"),
                    rep["latest_version"].as_str().unwrap_or("?"),
                    rep["policy"].as_str().unwrap_or("auto")
                );
            }
            Ok(())
        }
        Err(e) => {
            let mut st = load_update_state();
            st.last_error = Some(e.clone());
            save_update_state(&st);
            if background {
                Ok(())
            } else {
                Err(e)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_nist_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn semver_and_checksum_parsing() {
        assert!(is_newer_version("v0.5.2", "0.5.1"));
        assert!(is_newer_version("v1.0.0", "0.9.9"));
        assert!(!is_newer_version("v0.5.1", "0.5.1"));
        assert!(!is_newer_version("v0.5.0", "0.5.1"));
        assert!(is_newer_version("v0.5.2", "0.5.2-rc1"));

        let sums = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  meshforge-windows-x64.exe\n\
                    e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 *meshforge-linux-x64\n";
        assert_eq!(
            parse_sha256sum_for_asset(sums, "meshforge-windows-x64.exe").as_deref(),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
        assert_eq!(
            parse_sha256sum_for_asset(sums, "meshforge-linux-x64").as_deref(),
            Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
        );
        assert_eq!(parse_sha256sum_for_asset(sums, "missing"), None);
        assert_eq!(
            extract_tag_from_url("https://github.com/Davissss2/MeshForge/releases/tag/v0.6.0").as_deref(),
            Some("v0.6.0")
        );
    }
}
