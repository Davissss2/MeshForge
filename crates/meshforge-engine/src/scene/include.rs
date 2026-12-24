// Recursive, cycle-safe `include` preprocessor & CLI `--var` injector for `.mforge` and `.uidsl`.
// Enables composable multi-file projects (shared materials, rigs, tokens, components) with zero monoliths.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

const MAX_INCLUDE_DEPTH: usize = 16;

fn strip_quotes(s: &str) -> &str {
    let t = s.trim();
    if (t.starts_with('"') && t.ends_with('"') && t.len() >= 2)
        || (t.starts_with('\'') && t.ends_with('\'') && t.len() >= 2)
    {
        &t[1..t.len() - 1]
    } else {
        t
    }
}

/// Parse a standalone `include <path>` or optional `include? <path>` line.
/// Returns `Some((path, optional))` when the line is an include directive.
fn parse_include_line(line: &str) -> Option<(&str, bool)> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("//") {
        return None;
    }
    // Strip trailing inline comment (` # ...` or ` // ...`) outside quotes
    let mut end = trimmed.len();
    let mut in_q: Option<char> = None;
    let bytes = trimmed.as_bytes();
    for (i, ch) in trimmed.char_indices() {
        if let Some(q) = in_q {
            if ch == q {
                in_q = None;
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            in_q = Some(ch);
        } else if ch == '#' && (i == 0 || bytes[i - 1].is_ascii_whitespace()) {
            end = i;
            break;
        } else if ch == '/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            end = i;
            break;
        }
    }
    let clean = trimmed[..end].trim().trim_end_matches(';').trim();
    let (rest, optional) = if let Some(r) = clean.strip_prefix("include?") {
        (r, true)
    } else if let Some(r) = clean.strip_prefix("include") {
        if !r.starts_with(char::is_whitespace) {
            return None;
        }
        (r, false)
    } else {
        return None;
    };
    let path = strip_quotes(rest.trim());
    if path.is_empty() {
        None
    } else {
        Some((path, optional))
    }
}

/// Recursively expand `include "path"` and `include? "path"` directives relative to `base_dir`.
/// Guards against include cycles, excessive nesting depth, and restricted filesystem contexts.
pub fn resolve_includes(
    script: &str,
    base_dir: Option<&Path>,
    restrict_fs: bool,
) -> Result<String, String> {
    let mut stack: HashSet<PathBuf> = HashSet::new();
    resolve_inner(script, base_dir, restrict_fs, 0, &mut stack)
}

fn resolve_inner(
    script: &str,
    base_dir: Option<&Path>,
    restrict_fs: bool,
    depth: usize,
    stack: &mut HashSet<PathBuf>,
) -> Result<String, String> {
    if depth > MAX_INCLUDE_DEPTH {
        return Err(format!("include depth limit ({}) exceeded", MAX_INCLUDE_DEPTH));
    }
    let mut out = String::with_capacity(script.len());
    for line in script.lines() {
        if let Some((raw_path, optional)) = parse_include_line(line) {
            if restrict_fs {
                return Err(format!("include '{}' blocked in restricted filesystem mode", raw_path));
            }
            let p = Path::new(raw_path);
            let resolved = if p.is_absolute() {
                p.to_path_buf()
            } else if let Some(dir) = base_dir {
                dir.join(p)
            } else {
                p.to_path_buf()
            };
            if !resolved.exists() {
                if optional {
                    continue;
                }
                return Err(format!("include '{}' not found (resolved: {})", raw_path, resolved.display()));
            }
            let canon = std::fs::canonicalize(&resolved).unwrap_or_else(|_| resolved.clone());
            if !stack.insert(canon.clone()) {
                return Err(format!("cyclic include detected: {}", resolved.display()));
            }
            let child_src = std::fs::read_to_string(&resolved)
                .map_err(|e| format!("failed reading include '{}': {}", resolved.display(), e))?;
            let child_expanded = resolve_inner(
                child_src.trim_start_matches('\u{feff}'),
                resolved.parent(),
                restrict_fs,
                depth + 1,
                stack,
            )?;
            stack.remove(&canon);
            out.push_str(&child_expanded);
            if !child_expanded.ends_with('\n') {
                out.push('\n');
            }
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    Ok(out)
}

/// Format CLI `--var key=val` overrides as `.uidsl` `token` statements prepended to a script.
pub fn format_uidsl_vars(vars: &[(String, String)]) -> String {
    let mut out = String::new();
    for (k, v) in vars {
        let key = k.trim().trim_start_matches('$');
        if !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            out.push_str(&format!("token ${} {}\n", key, v.trim()));
        }
    }
    out
}

/// Parse a `KEY=VALUE` pair from CLI `--var`.
pub fn parse_var_arg(s: &str) -> Option<(String, String)> {
    let (k, v) = s.split_once('=')?;
    let k = k.trim().trim_start_matches('$');
    if k.is_empty() {
        return None;
    }
    Some((k.to_string(), v.to_string()))
}
