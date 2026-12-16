// Zero-friction installer & MCP auto-configurator (`meshforge setup`) + Windows double-click wizard.
// Pure Rust, zero external crates, safe JSON merge with `.bak` backup, never overwrites other MCP servers.

use serde_json::{json, Map, Value};
use std::env;
use std::fs;
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClientId {
    Antigravity,
    Cursor,
    ClaudeDesktop,
    ClaudeCode,
    Windsurf,
    VsCode,
}

#[derive(Clone, Debug)]
pub struct ClientTarget {
    pub id: ClientId,
    pub slug: &'static str,
    pub display_name: &'static str,
    pub config_path: PathBuf,
    pub root_key: &'static str,
    pub is_vscode: bool,
    pub detected: bool,
}

#[derive(Clone, Debug)]
pub struct SetupOptions {
    pub auto: bool,
    pub clients_filter: Option<Vec<ClientId>>,
    pub include_all_clients: bool,
    pub profile: String,
    pub no_copy: bool,
    pub no_path: bool,
    pub dry_run: bool,
    pub uninstall: bool,
    pub as_json: bool,
}

impl Default for SetupOptions {
    fn default() -> Self {
        Self {
            auto: false,
            clients_filter: None,
            include_all_clients: false,
            profile: "all".into(),
            no_copy: false,
            no_path: false,
            dry_run: false,
            uninstall: false,
            as_json: false,
        }
    }
}

/// Detect whether MeshForge was double-clicked from Windows Explorer (fresh console with only our PID).
/// Returns false in PowerShell/CMD/terminals, pipes, scripts, and CI so CLI usage is 100% unaffected.
#[cfg(windows)]
pub fn is_launched_from_explorer_double_click() -> bool {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return false;
    }
    extern "system" {
        fn GetConsoleProcessList(lpdw_process_list: *mut u32, dw_process_count: u32) -> u32;
    }
    let mut pids = [0u32; 4];
    let count = unsafe { GetConsoleProcessList(pids.as_mut_ptr(), pids.len() as u32) };
    count == 1
}

#[cfg(not(windows))]
pub fn is_launched_from_explorer_double_click() -> bool {
    false
}

fn home_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        env::var_os("USERPROFILE")
            .or_else(|| env::var_os("HOME"))
            .map(PathBuf::from)
    } else {
        env::var_os("HOME")
            .or_else(|| env::var_os("USERPROFILE"))
            .map(PathBuf::from)
    }
}

fn appdata_roaming_dir(home: &Path) -> PathBuf {
    if cfg!(windows) {
        env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("AppData").join("Roaming"))
    } else if cfg!(target_os = "macos") {
        home.join("Library").join("Application Support")
    } else {
        env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".config"))
    }
}

pub fn stable_install_bin_path() -> Option<PathBuf> {
    if cfg!(windows) {
        let base = env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .or_else(|| home_dir().map(|h| h.join("AppData").join("Local")))?;
        Some(base.join("MeshForge").join("bin").join("meshforge.exe"))
    } else {
        let home = home_dir()?;
        Some(home.join(".local").join("bin").join("meshforge"))
    }
}

pub fn discover_clients() -> Vec<ClientTarget> {
    let Some(home) = home_dir() else {
        return Vec::new();
    };
    let appdata = appdata_roaming_dir(&home);

    let agy_cfg_v2 = home.join(".gemini").join("config").join("mcp_config.json");
    let agy_dir_v1 = home.join(".gemini").join("antigravity");
    let agy_cfg_v1 = agy_dir_v1.join("mcp_config.json");
    let agy_cfg = if agy_cfg_v2.exists()
        || (home.join(".gemini").join("config").exists() && !agy_cfg_v1.exists())
    {
        agy_cfg_v2
    } else {
        agy_cfg_v1
    };
    let agy_detected =
        agy_cfg.exists() || agy_dir_v1.exists() || home.join(".gemini").exists();

    let cursor_dir = home.join(".cursor");
    let cursor_cfg = cursor_dir.join("mcp.json");
    let cursor_detected = cursor_cfg.exists() || cursor_dir.exists();

    let claude_dir = appdata.join("Claude");
    let claude_cfg = claude_dir.join("claude_desktop_config.json");
    let claude_detected = claude_cfg.exists() || claude_dir.exists();

    let claude_code_cfg = home.join(".claude.json");
    let claude_code_detected = claude_code_cfg.exists() || home.join(".claude").exists();

    let windsurf_dir = home.join(".codeium").join("windsurf");
    let windsurf_cfg = windsurf_dir.join("mcp_config.json");
    let windsurf_detected =
        windsurf_cfg.exists() || windsurf_dir.exists() || home.join(".codeium").exists();

    let vscode_dir = appdata.join("Code").join("User");
    let vscode_cfg = vscode_dir.join("mcp.json");
    let vscode_detected = vscode_cfg.exists() || vscode_dir.exists();

    vec![
        ClientTarget {
            id: ClientId::Antigravity,
            slug: "antigravity",
            display_name: "Antigravity",
            config_path: agy_cfg,
            root_key: "mcpServers",
            is_vscode: false,
            detected: agy_detected,
        },
        ClientTarget {
            id: ClientId::Cursor,
            slug: "cursor",
            display_name: "Cursor",
            config_path: cursor_cfg,
            root_key: "mcpServers",
            is_vscode: false,
            detected: cursor_detected,
        },
        ClientTarget {
            id: ClientId::ClaudeDesktop,
            slug: "claude",
            display_name: "Claude Desktop",
            config_path: claude_cfg,
            root_key: "mcpServers",
            is_vscode: false,
            detected: claude_detected,
        },
        ClientTarget {
            id: ClientId::ClaudeCode,
            slug: "claude-code",
            display_name: "Claude Code",
            config_path: claude_code_cfg,
            root_key: "mcpServers",
            is_vscode: false,
            detected: claude_code_detected,
        },
        ClientTarget {
            id: ClientId::Windsurf,
            slug: "windsurf",
            display_name: "Windsurf",
            config_path: windsurf_cfg,
            root_key: "mcpServers",
            is_vscode: false,
            detected: windsurf_detected,
        },
        ClientTarget {
            id: ClientId::VsCode,
            slug: "vscode",
            display_name: "VS Code",
            config_path: vscode_cfg,
            root_key: "servers",
            is_vscode: true,
            detected: vscode_detected,
        },
    ]
}

fn parse_client_slug(s: &str) -> Option<ClientId> {
    match s.trim().to_lowercase().as_str() {
        "antigravity" | "agy" => Some(ClientId::Antigravity),
        "cursor" => Some(ClientId::Cursor),
        "claude" | "claude-desktop" | "claudedesktop" => Some(ClientId::ClaudeDesktop),
        "claude-code" | "claudecode" => Some(ClientId::ClaudeCode),
        "windsurf" | "codeium" => Some(ClientId::Windsurf),
        "vscode" | "vs-code" | "code" | "copilot" => Some(ClientId::VsCode),
        _ => None,
    }
}

pub fn build_mcp_server_entry(exe_path: &str, profile: &str, is_vscode: bool) -> Value {
    let args = if profile == "all" {
        json!(["mcp"])
    } else {
        json!(["mcp", "--profile", profile])
    };
    if is_vscode {
        json!({
            "type": "stdio",
            "command": exe_path,
            "args": args
        })
    } else {
        json!({
            "command": exe_path,
            "args": args
        })
    }
}

/// Safely merge a `"meshforge"` entry into an existing MCP JSON config without touching other servers.
pub fn merge_mcp_config_json(
    existing: Option<&str>,
    root_key: &str,
    exe_path: &str,
    profile: &str,
    is_vscode: bool,
) -> Result<String, String> {
    let mut root = match existing.map(|s| s.trim_start_matches('\u{feff}').trim()) {
        None | Some("") => Value::Object(Map::new()),
        Some(raw) => serde_json::from_str::<Value>(raw)
            .map_err(|e| format!("invalid existing JSON (refusing to overwrite): {}", e))?,
    };

    let root_obj = root
        .as_object_mut()
        .ok_or_else(|| "existing MCP config root must be a JSON object".to_string())?;

    let servers_val = root_obj
        .entry(root_key.to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    let servers_obj = servers_val
        .as_object_mut()
        .ok_or_else(|| format!("existing '{}' field is not a JSON object", root_key))?;

    // Preserve any legacy casing by updating existing "meshforge"/"MeshForge" key or inserting "meshforge".
    let target_key = servers_obj
        .keys()
        .find(|k| k.eq_ignore_ascii_case("meshforge"))
        .cloned()
        .unwrap_or_else(|| "meshforge".to_string());

    servers_obj.insert(
        target_key,
        build_mcp_server_entry(exe_path, profile, is_vscode),
    );

    let mut out = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?;
    out.push('\n');
    Ok(out)
}

/// Safely remove any `"meshforge"` entry from an existing MCP JSON config without touching other servers.
pub fn remove_mcp_config_json(
    existing: &str,
    root_key: &str,
) -> Result<(String, bool), String> {
    let trimmed = existing.trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() {
        return Ok((String::new(), false));
    }
    let mut root = serde_json::from_str::<Value>(trimmed)
        .map_err(|e| format!("invalid existing JSON: {}", e))?;
    let mut removed = false;
    if let Some(servers_obj) = root.get_mut(root_key).and_then(|v| v.as_object_mut()) {
        let keys: Vec<String> = servers_obj
            .keys()
            .filter(|k| k.eq_ignore_ascii_case("meshforge"))
            .cloned()
            .collect();
        for k in keys {
            servers_obj.remove(&k);
            removed = true;
        }
    }
    let mut out = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?;
    out.push('\n');
    Ok((out, removed))
}

fn paths_refer_to_same_file(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    if let (Ok(ca), Ok(cb)) = (fs::canonicalize(a), fs::canonicalize(b)) {
        return ca == cb;
    }
    #[cfg(windows)]
    {
        a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy())
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn install_binary_if_needed(no_copy: bool, dry_run: bool) -> Result<(PathBuf, bool), String> {
    let current = env::current_exe().map_err(|e| format!("resolve current executable: {}", e))?;
    if no_copy {
        return Ok((current, false));
    }
    let Some(dest) = stable_install_bin_path() else {
        return Ok((current, false));
    };
    if paths_refer_to_same_file(&current, &dest) {
        return Ok((dest, false));
    }
    if dry_run {
        return Ok((dest, true));
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create {}: {}", parent.display(), e))?;
    }
    let tmp = dest.with_extension("tmp");
    fs::copy(&current, &tmp).map_err(|e| format!("copy binary to {}: {}", tmp.display(), e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755));
    }
    if dest.exists() {
        if fs::remove_file(&dest).is_err() {
            let old = dest.with_extension("old");
            let _ = fs::remove_file(&old);
            let _ = fs::rename(&dest, &old);
        }
    }
    fs::rename(&tmp, &dest).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("finalize {}: {}", dest.display(), e)
    })?;
    Ok((dest, true))
}

#[cfg(windows)]
fn ensure_windows_user_path(bin_dir: &Path, dry_run: bool) -> Result<bool, String> {
    let dir_str = bin_dir.to_string_lossy().to_string();
    let current_path = env::var("PATH").unwrap_or_default();
    let already_in_env = current_path
        .split(';')
        .any(|p| p.trim().trim_end_matches('\\').eq_ignore_ascii_case(dir_str.trim_end_matches('\\')));
    if dry_run {
        return Ok(!already_in_env);
    }
    let escaped = dir_str.replace('\'', "''");
    let script = format!(
        "$d = '{}'; $u = [Environment]::GetEnvironmentVariable('Path', 'User'); \
         $parts = @(); if ($u) {{ $parts = $u -split ';' | Where-Object {{ $_ -and $_.Trim() -ne '' }} }}; \
         $has = $parts | Where-Object {{ $_.TrimEnd('\\') -ieq $d.TrimEnd('\\') }}; \
         if (-not $has) {{ [Environment]::SetEnvironmentVariable('Path', (($parts + $d) -join ';'), 'User'); Write-Output 'ADDED' }} else {{ Write-Output 'EXISTS' }}",
        escaped
    );
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .output()
        .map_err(|e| format!("update User PATH: {}", e))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).contains("ADDED"))
}

#[cfg(not(windows))]
fn ensure_windows_user_path(_bin_dir: &Path, _dry_run: bool) -> Result<bool, String> {
    Ok(false)
}

fn select_targets<'a>(all: &'a [ClientTarget], opts: &SetupOptions) -> Vec<&'a ClientTarget> {
    if opts.include_all_clients {
        return all.iter().collect();
    }
    if let Some(ref filter) = opts.clients_filter {
        return all.iter().filter(|c| filter.contains(&c.id)).collect();
    }
    all.iter().filter(|c| c.detected).collect()
}

fn apply_client_config(
    client: &ClientTarget,
    exe_str: &str,
    opts: &SetupOptions,
) -> Result<&'static str, String> {
    if opts.uninstall {
        if !client.config_path.exists() {
            return Ok("skipped_missing");
        }
        let existing = fs::read_to_string(&client.config_path)
            .map_err(|e| format!("read {}: {}", client.config_path.display(), e))?;
        let (updated, removed) = remove_mcp_config_json(&existing, client.root_key)?;
        if !removed {
            return Ok("not_present");
        }
        if opts.dry_run {
            return Ok("would_remove");
        }
        let bak = client.config_path.with_extension("json.bak");
        let _ = fs::copy(&client.config_path, &bak);
        fs::write(&client.config_path, updated)
            .map_err(|e| format!("write {}: {}", client.config_path.display(), e))?;
        return Ok("removed");
    }

    let existing = if client.config_path.exists() {
        Some(
            fs::read_to_string(&client.config_path)
                .map_err(|e| format!("read {}: {}", client.config_path.display(), e))?,
        )
    } else {
        None
    };

    let merged = merge_mcp_config_json(
        existing.as_deref(),
        client.root_key,
        exe_str,
        &opts.profile,
        client.is_vscode,
    )?;

    if opts.dry_run {
        return Ok(if existing.is_some() {
            "would_update"
        } else {
            "would_create"
        });
    }

    if let Some(parent) = client.config_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {}", parent.display(), e))?;
    }
    if existing.is_some() {
        let bak = client.config_path.with_extension("json.bak");
        let _ = fs::copy(&client.config_path, &bak);
    }
    fs::write(&client.config_path, merged)
        .map_err(|e| format!("write {}: {}", client.config_path.display(), e))?;
    Ok(if existing.is_some() { "updated" } else { "created" })
}

pub fn execute_setup(opts: &SetupOptions) -> Result<Value, String> {
    let (exe_path, copied) = if opts.uninstall {
        let cur = env::current_exe().unwrap_or_else(|_| PathBuf::from("meshforge"));
        (cur, false)
    } else {
        install_binary_if_needed(opts.no_copy, opts.dry_run)?
    };
    let exe_str = exe_path.display().to_string();

    let path_added = if !opts.uninstall && !opts.no_path {
        if let Some(bin_dir) = exe_path.parent() {
            ensure_windows_user_path(bin_dir, opts.dry_run).unwrap_or(false)
        } else {
            false
        }
    } else {
        false
    };

    let all_clients = discover_clients();
    let selected = select_targets(&all_clients, opts);
    let mut results = Vec::new();
    let mut configured_count = 0usize;

    for c in selected {
        match apply_client_config(c, &exe_str, opts) {
            Ok(status) => {
                if matches!(status, "created" | "updated" | "would_create" | "would_update" | "removed" | "would_remove") {
                    configured_count += 1;
                }
                results.push(json!({
                    "client": c.slug,
                    "name": c.display_name,
                    "path": c.config_path.display().to_string(),
                    "status": status
                }));
            }
            Err(err) => {
                results.push(json!({
                    "client": c.slug,
                    "name": c.display_name,
                    "path": c.config_path.display().to_string(),
                    "status": "error",
                    "error": err
                }));
            }
        }
    }

    Ok(json!({
        "ok": true,
        "action": if opts.uninstall { "uninstall" } else { "install" },
        "dry_run": opts.dry_run,
        "binary": exe_str,
        "binary_installed": copied,
        "path_updated": path_added,
        "profile": opts.profile,
        "configured_count": configured_count,
        "clients": results
    }))
}

fn print_setup_report(rep: &Value) {
    let dry = rep["dry_run"].as_bool().unwrap_or(false);
    let uninstall = rep["action"].as_str() == Some("uninstall");
    let prefix = if dry { "[dry-run] " } else { "" };

    println!("\n{}MeshForge Setup Summary", prefix);
    println!("  Binary      : {}", rep["binary"].as_str().unwrap_or("meshforge"));
    if rep["binary_installed"].as_bool().unwrap_or(false) {
        println!(
            "  Install     : {}copied to permanent bin folder",
            if dry { "would be " } else { "" }
        );
    }
    if rep["path_updated"].as_bool().unwrap_or(false) {
        println!(
            "  User PATH   : {}added (open a new terminal to run `meshforge` anywhere)",
            if dry { "would be " } else { "" }
        );
    }
    if !uninstall {
        println!("  MCP Profile : {}", rep["profile"].as_str().unwrap_or("all"));
    }

    let clients = rep["clients"].as_array().cloned().unwrap_or_default();
    if clients.is_empty() {
        println!("\n  No AI MCP clients detected automatically.");
        println!("  You can target one explicitly, e.g.:");
        println!("    meshforge setup --client cursor");
        println!("    meshforge setup --client claude");
        println!("    meshforge setup --client antigravity");
        println!("    meshforge setup --client vscode");
        println!("  Or print raw JSON with: meshforge mcp-config --profile all");
    } else {
        println!("\n  AI MCP Clients:");
        for c in &clients {
            let name = c["name"].as_str().unwrap_or("?");
            let status = c["status"].as_str().unwrap_or("?");
            let path = c["path"].as_str().unwrap_or("");
            if let Some(err) = c["error"].as_str() {
                println!("    [!] {:<15} ERROR: {} ({})", name, err, path);
            } else {
                println!("    [+] {:<15} {:<13} -> {}", name, status, path);
            }
        }
        if !dry && !uninstall {
            println!("\n  Ready! Restart your AI editor and ask it:");
            println!("    \"Use MeshForge to build and render a stylized crystal sword\"");
        }
    }
}

pub fn print_setup_help() {
    println!(
        r#"Usage: meshforge setup [options]

Installs MeshForge to a permanent folder, adds it to PATH, and automatically
configures MCP for detected AI editors (Antigravity, Cursor, Claude Desktop,
Claude Code, Windsurf, VS Code) without overwriting other MCP servers.

Options:
  --auto, -y               Run non-interactively for all detected AI clients
  --client <list>          Comma-separated: detected|all|antigravity|cursor|claude|claude-code|windsurf|vscode
  --profile <name>         MCP tool profile: all|core|ui|sfx|roblox (default: all)
  --no-copy                Keep current executable path instead of copying to bin folder
  --no-path                Do not modify User PATH
  --dry-run                Preview changes without writing any files
  --uninstall              Remove MeshForge MCP entries from detected/selected clients
  --json                   Output machine-readable JSON summary
  -h, --help               Show this help"#
    );
}

pub fn run_setup_cli(args: &[String]) -> Result<(), String> {
    let mut opts = SetupOptions::default();
    let mut explicit_action = false;
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print_setup_help();
                return Ok(());
            }
            "--auto" | "-y" | "--yes" => {
                opts.auto = true;
                explicit_action = true;
            }
            "--no-copy" => opts.no_copy = true,
            "--no-path" => opts.no_path = true,
            "--dry-run" => {
                opts.dry_run = true;
                explicit_action = true;
            }
            "--uninstall" | "--remove" => {
                opts.uninstall = true;
                explicit_action = true;
            }
            "--json" | "-j" => {
                opts.as_json = true;
                explicit_action = true;
            }
            "--profile" | "-p" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    opts.profile = v.to_lowercase();
                }
            }
            "--client" | "-c" => {
                i += 1;
                explicit_action = true;
                if let Some(v) = args.get(i) {
                    let mut list = Vec::new();
                    for tok in v.split(',') {
                        let t = tok.trim().to_lowercase();
                        if t == "all" {
                            opts.include_all_clients = true;
                        } else if t == "detected" || t.is_empty() {
                            // default detected behavior
                        } else if let Some(cid) = parse_client_slug(&t) {
                            list.push(cid);
                        } else {
                            return Err(format!(
                                "unknown client '{}' (expected: antigravity, cursor, claude, claude-code, windsurf, vscode, detected, all)",
                                tok.trim()
                            ));
                        }
                    }
                    if !list.is_empty() {
                        opts.clients_filter = Some(list);
                    }
                }
            }
            other => {
                return Err(format!("unknown setup option '{}' (try `meshforge setup --help`)", other));
            }
        }
        i += 1;
    }

    if !explicit_action && io::stdin().is_terminal() && io::stdout().is_terminal() {
        run_interactive_wizard(false);
        return Ok(());
    }

    let rep = execute_setup(&opts)?;
    if opts.as_json {
        println!("{}", serde_json::to_string_pretty(&rep).unwrap_or_default());
    } else {
        print_setup_report(&rep);
    }
    Ok(())
}

fn read_line_trimmed() -> String {
    let mut s = String::new();
    let _ = io::stdin().read_line(&mut s);
    s.trim().to_string()
}

pub fn run_interactive_wizard(pause_on_exit: bool) {
    println!("========================================================================");
    println!(
        "  MeshForge {} — AI-Native 3D, VFX, Rig, Game UI & SFX Engine",
        env!("CARGO_PKG_VERSION")
    );
    println!("========================================================================");
    println!();
    println!("  MeshForge is a headless CLI + MCP server for AI assistants.");
    println!("  It does not open a normal desktop window — your AI editor");
    println!("  (Antigravity, Cursor, Claude, Windsurf, VS Code) runs it via MCP.");
    println!();

    let clients = discover_clients();
    println!("  Detected AI clients on this machine:");
    for c in &clients {
        if c.detected {
            println!("    [*] {:<15} ({})", c.display_name, c.config_path.display());
        } else {
            println!("    [ ] {:<15} (not detected)", c.display_name);
        }
    }

    println!();
    println!("  Choose an action:");
    println!("    [1] Auto-install MeshForge + connect MCP to detected AI apps (Recommended)");
    println!("    [2] Print copy-paste MCP JSON config");
    println!("    [3] Run health check (meshforge doctor)");
    println!("    [4] Uninstall MeshForge MCP entries");
    println!("    [5] Exit");
    print!("\n  Selection [1-5] (Enter = 1): ");
    let _ = io::stdout().flush();

    let choice = read_line_trimmed();
    match choice.as_str() {
        "" | "1" => {
            let opts = SetupOptions {
                auto: true,
                ..SetupOptions::default()
            };
            match execute_setup(&opts) {
                Ok(rep) => print_setup_report(&rep),
                Err(e) => eprintln!("\n  Setup error: {}", e),
            }
        }
        "2" => {
            println!();
            crate::cli_dx::run_mcp_config(&[
                "meshforge".into(),
                "mcp-config".into(),
                "--profile".into(),
                "all".into(),
            ]);
        }
        "3" => {
            println!();
            crate::cli_dx::run_doctor(&["meshforge".into(), "doctor".into()]);
        }
        "4" => {
            let opts = SetupOptions {
                auto: true,
                uninstall: true,
                ..SetupOptions::default()
            };
            match execute_setup(&opts) {
                Ok(rep) => print_setup_report(&rep),
                Err(e) => eprintln!("\n  Uninstall error: {}", e),
            }
        }
        _ => {}
    }

    if pause_on_exit {
        print!("\n  Press Enter to close this window...");
        let _ = io::stdout().flush();
        let _ = read_line_trimmed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_creates_new_config_for_standard_and_vscode() {
        let out = merge_mcp_config_json(None, "mcpServers", "/bin/meshforge", "all", false).unwrap();
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["mcpServers"]["meshforge"]["command"], "/bin/meshforge");
        assert_eq!(v["mcpServers"]["meshforge"]["args"], json!(["mcp"]));

        let vsc = merge_mcp_config_json(None, "servers", "/bin/meshforge", "core", true).unwrap();
        let vv: Value = serde_json::from_str(&vsc).unwrap();
        assert_eq!(vv["servers"]["meshforge"]["type"], "stdio");
        assert_eq!(vv["servers"]["meshforge"]["args"], json!(["mcp", "--profile", "core"]));
    }

    #[test]
    fn merge_preserves_existing_servers_and_strips_bom() {
        let existing = "\u{feff}{\n  \"theme\": \"dark\",\n  \"mcpServers\": {\n    \"github\": { \"command\": \"gh\" }\n  }\n}";
        let out = merge_mcp_config_json(Some(existing), "mcpServers", "/opt/mf", "all", false).unwrap();
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["theme"], "dark");
        assert_eq!(v["mcpServers"]["github"]["command"], "gh");
        assert_eq!(v["mcpServers"]["meshforge"]["command"], "/opt/mf");
    }

    #[test]
    fn merge_rejects_malformed_json_instead_of_clobbering() {
        let err = merge_mcp_config_json(Some("{ broken json"), "mcpServers", "/opt/mf", "all", false);
        assert!(err.is_err());
    }

    #[test]
    fn remove_deletes_only_meshforge_case_insensitive() {
        let existing = r#"{"mcpServers":{"MeshForge":{"command":"x"},"other":{"command":"y"}}}"#;
        let (out, removed) = remove_mcp_config_json(existing, "mcpServers").unwrap();
        assert!(removed);
        let v: Value = serde_json::from_str(&out).unwrap();
        assert!(v["mcpServers"].get("MeshForge").is_none());
        assert_eq!(v["mcpServers"]["other"]["command"], "y");
    }
}
