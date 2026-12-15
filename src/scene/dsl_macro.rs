// Compact DSL Preprocessor: `let`, `repeat N [var] { ... }`, `macro name [p1,p2] { ... }`, `call name ...`
// Plus safe inline math evaluation (`$i*0.3+1`, `sin($t*6.28)`, etc.) with zero crate deps.

use std::collections::BTreeMap;

use super::dsl_math::{eval_line_tokens, line_needs_math_eval, split_top_level_commas};
pub use super::dsl_math::eval_math_str;
use super::eval::fmt_f;
use super::types::DslMacroDef;

pub(super) struct ExpandResult {
    pub lines: Vec<String>,
    pub truncated: bool,
    pub warnings: Vec<String>,
}

const MAX_REPEAT: usize = 512;
const MAX_DEPTH: usize = 24;
const MAX_EXPANDED_LINES: usize = 16384;

/// Split script into top-level statements while respecting quotes, `#` line comments, and `{ ... }` blocks.
pub(super) fn split_top_level(script: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote_char: Option<char> = None;
    let mut in_comment = false;
    let mut brace_depth = 0usize;
    let chars: Vec<char> = script.chars().collect();
    for i in 0..chars.len() {
        let ch = chars[i];
        if in_comment {
            if ch == '\n' {
                in_comment = false;
                if brace_depth > 0 { cur.push('\n'); }
            }
            continue;
        }
        let at_line_start = match cur.rfind('\n') {
            Some(pos) => cur[pos + 1..].trim().is_empty(),
            None => cur.trim().is_empty(),
        };
        if quote_char.is_none() && ch == '#' && at_line_start {
            in_comment = true;
            if brace_depth == 0 {
                cur.clear();
            }
            continue;
        }
        if let Some(q) = quote_char {
            if ch == q {
                quote_char = None;
            }
            cur.push(ch);
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote_char = Some(ch);
            cur.push(ch);
            continue;
        }
        if quote_char.is_none() {
            if ch == '{' {
                let is_var_interp = i > 0 && chars[i - 1] == '$';
                if !is_var_interp {
                    brace_depth += 1;
                }
                cur.push(ch);
                continue;
            }
            if ch == '}' && brace_depth > 0 {
                // Only close block braces, never `${var}` variable interpolation braces
                let in_var_interp = cur.rfind("${").map(|p| cur[p..].find('}').is_none()).unwrap_or(false);
                if !in_var_interp {
                    brace_depth -= 1;
                    cur.push(ch);
                    if brace_depth == 0 {
                        // Keep `else { ... }` attached to its preceding `if ... { ... }` block
                        let mut k = i + 1;
                        while k < chars.len() && chars[k].is_whitespace() {
                            k += 1;
                        }
                        let is_else = k + 4 <= chars.len()
                            && chars[k..k + 4].iter().collect::<String>().eq_ignore_ascii_case("else")
                            && (k + 4 == chars.len() || chars[k + 4].is_whitespace() || chars[k + 4] == '{');
                        if !is_else {
                            out.push(std::mem::take(&mut cur));
                        }
                    }
                    continue;
                }
            }
            if brace_depth == 0 && ch == '\n' {
                if !cur.trim().is_empty() { out.push(std::mem::take(&mut cur)); }
                continue;
            }
            if brace_depth == 0 && ch == ';' {
                let prev = if i > 0 { chars[i - 1] } else { ' ' };
                let next = if i + 1 < chars.len() { chars[i + 1] } else { ' ' };
                if (prev.is_ascii_digit() || prev == '.' || prev == ')') && (next.is_ascii_digit() || next == '-' || next == '.') {
                    cur.push(ch);
                } else if !cur.trim().is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                continue;
            }
        }
        cur.push(ch);
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out
}

/// Expand `let`, `macro`, `call`, and `repeat` into flat DSL statements.
#[allow(dead_code)]
pub fn expand_dsl(script: &str) -> Vec<String> {
    expand_dsl_checked(script).0
}

/// Expand DSL and report whether `MAX_EXPANDED_LINES` truncation occurred.
pub fn expand_dsl_checked(script: &str) -> (Vec<String>, bool) {
    let mut vars: BTreeMap<String, String> = BTreeMap::new();
    let mut macros: BTreeMap<String, DslMacroDef> = BTreeMap::new();
    expand_dsl_with_env(script, &mut vars, &mut macros)
}

/// Expand DSL using persistent `vars` and `macros` maps (carried across `SceneEngine::exec` turns).
#[allow(dead_code)]
pub(super) fn expand_dsl_with_env(
    script: &str,
    vars: &mut BTreeMap<String, String>,
    macros: &mut BTreeMap<String, DslMacroDef>,
) -> (Vec<String>, bool) {
    let empty_pin = BTreeMap::new();
    expand_dsl_with_env_pinned(script, vars, macros, &empty_pin)
}

/// Expand DSL while preserving `pinned_vars` (e.g. CLI `--var`) across top-level `clear`/`reset`.
pub(super) fn expand_dsl_with_env_pinned(
    script: &str,
    vars: &mut BTreeMap<String, String>,
    macros: &mut BTreeMap<String, DslMacroDef>,
    pinned_vars: &BTreeMap<String, String>,
) -> (Vec<String>, bool) {
    let res = expand_dsl_with_diagnostics(script, vars, macros, pinned_vars);
    (res.lines, res.truncated)
}

/// Expand DSL and collect expansion warnings (such as macro argument count mismatches) for `lint`.
pub(super) fn expand_dsl_with_diagnostics(
    script: &str,
    vars: &mut BTreeMap<String, String>,
    macros: &mut BTreeMap<String, DslMacroDef>,
    pinned_vars: &BTreeMap<String, String>,
) -> ExpandResult {
    let mut out: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut truncated = false;
    expand_block(script, vars, macros, pinned_vars, &mut out, &mut warnings, 0, 0.0, &mut truncated);
    ExpandResult {
        lines: out,
        truncated,
        warnings,
    }
}

fn expand_block(
    script: &str,
    vars: &mut BTreeMap<String, String>,
    macros: &mut BTreeMap<String, DslMacroDef>,
    pinned_vars: &BTreeMap<String, String>,
    out: &mut Vec<String>,
    warnings: &mut Vec<String>,
    depth: usize,
    time_offset: f32,
    truncated: &mut bool,
) {
    if depth > MAX_DEPTH || out.len() >= MAX_EXPANDED_LINES {
        *truncated = true;
        return;
    }
    for raw in split_top_level(script) {
        if out.len() >= MAX_EXPANDED_LINES {
            *truncated = true;
            break;
        }
        let s = raw.trim();
        if s.is_empty() || s.starts_with('#') || s.starts_with("//") {
            continue;
        }
        let lower_head = s.split_whitespace().next().unwrap_or("").to_lowercase();

        // Reset persistent vars/macros on top-level `clear`/`reset`, preserving CLI `--var` overrides
        if depth == 0 && (lower_head == "clear" || lower_head == "reset") {
            vars.clear();
            macros.clear();
            for (k, v) in pinned_vars {
                vars.insert(k.clone(), v.clone());
            }
            out.push(s.to_string());
            continue;
        }

        // `let x = expr` / `let x expr` (unconditional) or `let? x = default` / `param x = default` (default if unset)
        if matches!(lower_head.as_str(), "let" | "var" | "let?" | "var?" | "param") {
            let is_default = matches!(lower_head.as_str(), "let?" | "var?" | "param");
            let rest = s[lower_head.len()..].trim();
            let (name, expr_raw) = if let Some((k, v)) = rest.split_once('=') {
                (k.trim(), v.trim())
            } else if let Some((k, v)) = rest.split_once(char::is_whitespace) {
                (k.trim(), v.trim())
            } else {
                continue;
            };
            let clean_name = name.trim_start_matches('$');
            if !clean_name.is_empty() && (!is_default || !vars.contains_key(clean_name)) {
                let sub = substitute_vars_bare_math(expr_raw, vars);
                let val = eval_math_str(&sub).map(fmt_f).unwrap_or(sub);
                vars.insert(clean_name.to_string(), val);
            }
            continue;
        }

        // `macro name [p1,p2,...] { body }` or `macro name(p1, p2) { body }`
        if lower_head == "macro" || lower_head == "def" {
            if let (Some(lb), Some(rb)) = (s.find('{'), s.rfind('}')) {
                if rb > lb {
                    let header = s[lower_head.len()..lb].trim();
                    let body = s[lb + 1..rb].to_string();
                    let (mname_raw, rest_params) = if let Some(lp) = header.find('(') {
                        let name = header[..lp].trim();
                        let inner = header[lp + 1..].trim().trim_end_matches(')').trim();
                        (name, inner)
                    } else if let Some((name, rest)) = header.split_once(char::is_whitespace) {
                        (name.trim(), rest.trim())
                    } else {
                        (header, "")
                    };
                    if !mname_raw.is_empty() {
                        let params: Vec<String> = rest_params
                            .split(|c: char| c.is_whitespace() || c == ',' || c == '(' || c == ')' || c == '[' || c == ']')
                            .map(|p| p.trim().trim_start_matches('$').to_string())
                            .filter(|p| !p.is_empty())
                            .collect();
                        macros.insert(mname_raw.to_lowercase(), DslMacroDef { params, body });
                    }
                    continue;
                }
            }
        }

        // `at_time <offset> { body }` (nestable relative timeline shift for reusable VFX/anim blocks)
        if matches!(lower_head.as_str(), "at_time" | "time_offset" | "tshift") {
            if let (Some(lb), Some(rb)) = (s.find('{'), s.rfind('}')) {
                if rb > lb {
                    let expr_raw = substitute_vars(s[lower_head.len()..lb].trim(), vars);
                    let dt = eval_math_str(&expr_raw)
                        .or_else(|| expr_raw.trim().parse::<f32>().ok())
                        .unwrap_or(0.0);
                    let body = &s[lb + 1..rb];
                    expand_block(body, vars, macros, pinned_vars, out, warnings, depth + 1, time_offset + dt, truncated);
                    continue;
                }
            }
        }

        // `if <cond> { body } [else { else_body }]`
        if lower_head == "if" {
            if let Some((cond_raw, then_body, else_body)) = parse_if_block(s) {
                let cond_sub = substitute_vars(cond_raw, vars);
                if eval_condition(&cond_sub) {
                    expand_block(then_body, vars, macros, pinned_vars, out, warnings, depth + 1, time_offset, truncated);
                } else if let Some(eb) = else_body {
                    expand_block(eb, vars, macros, pinned_vars, out, warnings, depth + 1, time_offset, truncated);
                }
                continue;
            }
        }

        // `repeat <N> [var] { body }`
        if lower_head == "repeat" || lower_head == "for" {
            if let (Some(lb), Some(rb)) = (s.find('{'), s.rfind('}')) {
                if rb > lb {
                    let header = substitute_vars(s[lower_head.len()..lb].trim(), vars);
                    let body = &s[lb + 1..rb];
                    let htoks: Vec<&str> = header.split_whitespace().collect();
                    let count_str = htoks.first().copied().unwrap_or("0");
                    let count = eval_math_str(count_str)
                        .map(|f| f.round().max(0.0) as usize)
                        .or_else(|| count_str.parse::<usize>().ok())
                        .unwrap_or(0)
                        .min(MAX_REPEAT);
                    let var_name = htoks
                        .get(1)
                        .map(|v| {
                            v.trim_matches(|c: char| matches!(c, '[' | ']' | '(' | ')' | '$' | ','))
                                .to_string()
                        })
                        .filter(|v| !v.is_empty())
                        .unwrap_or_else(|| "i".to_string());
                    let prev_i = vars.get(&var_name).cloned();
                    let prev_t = vars.get("t").cloned();
                    let denom = if count > 1 { (count - 1) as f32 } else { 1.0 };
                    for idx in 0..count {
                        if out.len() >= MAX_EXPANDED_LINES { *truncated = true; break; }
                        vars.insert(var_name.clone(), idx.to_string());
                        vars.insert("t".to_string(), fmt_f(idx as f32 / denom));
                        expand_block(body, vars, macros, pinned_vars, out, warnings, depth + 1, time_offset, truncated);
                    }
                    match prev_i {
                        Some(v) => { vars.insert(var_name, v); }
                        None => { vars.remove(&var_name); }
                    }
                    match prev_t {
                        Some(v) => { vars.insert("t".to_string(), v); }
                        None => { vars.remove("t"); }
                    }
                    continue;
                }
            }
        }

        // `call <macroName> [args...]` (supports space-sep, comma-sep `a,b,c`, mixed `id x,y,z rx,ry,rz`, `name(a,b)`, and `param=val`)
        if lower_head == "call" {
            let sub_line = substitute_vars(s, vars);
            let after_call = sub_line.get(4..).unwrap_or("").trim();
            let (mname_raw, raw_args_uneval) = split_macro_call_head(after_call);
            let raw_args = eval_line_tokens(raw_args_uneval);
            if let Some(mdef) = macros.get(&mname_raw.to_lowercase()).cloned() {
                let (bound_args, warn) = parse_macro_call_args(mname_raw, &raw_args, &mdef.params);
                if let Some(w) = warn {
                    warnings.push(w);
                }
                let mut saved: Vec<(String, Option<String>)> = Vec::new();
                for (pname, arg_val) in bound_args {
                    saved.push((pname.clone(), vars.get(&pname).cloned()));
                    vars.insert(pname, arg_val);
                }
                expand_block(&mdef.body, vars, macros, pinned_vars, out, warnings, depth + 1, time_offset, truncated);
                for (pname, old) in saved {
                    match old {
                        Some(v) => { vars.insert(pname, v); }
                        None => { vars.remove(&pname); }
                    }
                }
                continue;
            }
        }

        // Direct macro invocation shorthand if first word (or `name(...)`) matches a defined macro
        let direct_head = lower_head.split('(').next().unwrap_or(&lower_head);
        if let Some(mdef) = macros.get(direct_head).cloned() {
            let sub_line = substitute_vars(s, vars);
            let (mname_raw, raw_args_uneval) = split_macro_call_head(&sub_line);
            let raw_args = eval_line_tokens(raw_args_uneval);
            let (bound_args, warn) = parse_macro_call_args(mname_raw, &raw_args, &mdef.params);
            if let Some(w) = warn {
                warnings.push(w);
            }
            let mut saved: Vec<(String, Option<String>)> = Vec::new();
            for (pname, arg_val) in bound_args {
                saved.push((pname.clone(), vars.get(&pname).cloned()));
                vars.insert(pname, arg_val);
            }
            expand_block(&mdef.body, vars, macros, pinned_vars, out, warnings, depth + 1, time_offset, truncated);
            for (pname, old) in saved {
                match old {
                    Some(v) => { vars.insert(pname, v); }
                    None => { vars.remove(&pname); }
                }
            }
            continue;
        }

        // Normal DSL statement: substitute $vars and evaluate inline math sub-expressions
        let emitted = if vars.is_empty() && !line_needs_math_eval(s) {
            s.to_string()
        } else {
            let sub = substitute_vars(s, vars);
            eval_line_tokens(&sub)
        };
        if time_offset.abs() > 1e-6 {
            out.push(shift_statement_time(&emitted, time_offset));
        } else {
            out.push(emitted);
        }
    }
}

/// Shift timeline timestamps on emitted DSL statements inside `at_time <offset> { ... }`.
fn shift_statement_time(line: &str, dt: f32) -> String {
    let mut toks: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    for ch in line.chars() {
        if let Some(q) = quote {
            cur.push(ch);
            if ch == q { quote = None; }
        } else if ch == '"' || ch == '\'' {
            quote = Some(ch);
            cur.push(ch);
        } else if ch.is_whitespace() {
            if !cur.is_empty() { toks.push(std::mem::take(&mut cur)); }
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() { toks.push(cur); }
    if toks.is_empty() { return line.to_string(); }

    let shift_idx = |toks: &mut Vec<String>, idx: usize| {
        if let Some(s) = toks.get(idx) {
            if let Ok(v) = s.parse::<f32>() {
                toks[idx] = fmt_f((v + dt).max(0.0));
            }
        }
    };
    let shift_kv = |toks: &mut Vec<String>, keys: &[&str]| {
        for tok in toks.iter_mut().skip(1) {
            if let Some((k, v)) = tok.split_once('=') {
                let kl = k.to_lowercase();
                if keys.iter().any(|&kk| kk == kl) {
                    if let Some((a, b)) = v.split_once("..") {
                        if let (Ok(va), Ok(vb)) = (a.parse::<f32>(), b.parse::<f32>()) {
                            *tok = format!("{}={}..{}", k, fmt_f((va + dt).max(0.0)), fmt_f((vb + dt).max(0.0)));
                        }
                    } else if let Ok(val) = v.parse::<f32>() {
                        *tok = format!("{}={}", k, fmt_f((val + dt).max(0.0)));
                    }
                }
            }
        }
    };

    let head = toks[0].to_lowercase();
    match head.as_str() {
        "kf" => {
            if toks.len() >= 3 && toks[2].parse::<f32>().is_ok() {
                shift_idx(&mut toks, 2);
            } else if toks.len() >= 4 && toks[3].parse::<f32>().is_ok() {
                shift_idx(&mut toks, 3);
            }
        }
        "key" => {
            if toks.get(1).map(|s| matches!(s.as_str(), "del" | "rm")).unwrap_or(false) {
                if toks.len() >= 5 && toks[4].parse::<f32>().is_ok() {
                    shift_idx(&mut toks, 4);
                } else if toks.len() >= 6 && toks[5].parse::<f32>().is_ok() {
                    shift_idx(&mut toks, 5);
                }
            } else if toks.len() >= 4 && toks[3].parse::<f32>().is_ok() {
                shift_idx(&mut toks, 3);
            } else if toks.len() >= 5 && toks[4].parse::<f32>().is_ok() {
                shift_idx(&mut toks, 4);
            }
        }
        "sfx" | "cam_fov" => shift_idx(&mut toks, 1),
        "event" | "space_switch" => shift_idx(&mut toks, 2),
        "pose_key" => shift_idx(&mut toks, 3),
        "hitstop" => {
            if toks.len() >= 2 && toks[1].parse::<f32>().is_ok() {
                shift_idx(&mut toks, 1);
            } else if toks.len() >= 3 && toks[2].parse::<f32>().is_ok() {
                shift_idx(&mut toks, 2);
            }
        }
        "emitter" | "motion_trail" | "follow_path" | "lipsync" => {
            shift_kv(&mut toks, &["t0", "t1", "start", "end"]);
        }
        "fx_anime" | "nla" | "cam" | "camera" => {
            shift_kv(&mut toks, &["t0", "t1", "start", "t", "t_fire"]);
        }
        _ => {
            shift_kv(&mut toks, &["t0", "t1"]);
        }
    }
    toks.join(" ")
}

fn split_macro_call_head(s: &str) -> (&str, &str) {
    let s = s.trim();
    if let Some(lp) = s.find('(') {
        let before = s[..lp].trim();
        if !before.is_empty() && !before.contains(char::is_whitespace) {
            let rest = s[lp + 1..].trim();
            let inner = rest.strip_suffix(')').unwrap_or(rest).trim();
            return (before, inner);
        }
    }
    match s.split_once(char::is_whitespace) {
        Some((h, r)) => (h.trim(), r.trim()),
        None => (s, ""),
    }
}

fn is_comma_splittable(tok: &str, was_quoted: bool) -> bool {
    !was_quoted
        && tok.contains(',')
        && !tok.contains('=')
        && !tok.starts_with('@')
        && !tok.contains(';')
        && !tok.contains('|')
}

fn parse_macro_call_args(
    macro_name: &str,
    raw_args: &str,
    params: &[String],
) -> (Vec<(String, String)>, Option<String>) {
    let mut raw_toks: Vec<(String, bool)> = Vec::new();
    let mut cur = String::new();
    let mut cur_quoted = false;
    let mut quote: Option<char> = None;
    let mut depth = 0usize;
    let mut saw_ws = false;
    for ch in raw_args.chars() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            } else {
                cur.push(ch);
            }
        } else if ch == '"' || ch == '\'' {
            quote = Some(ch);
            cur_quoted = true;
        } else if ch == '(' || ch == '[' {
            depth += 1;
            cur.push(ch);
        } else if (ch == ')' || ch == ']') && depth > 0 {
            depth -= 1;
            cur.push(ch);
        } else if ch.is_whitespace() && depth == 0 {
            saw_ws = true;
            let trimmed = if cur_quoted { cur.as_str() } else { cur.trim().trim_end_matches(',') };
            if !trimmed.is_empty() || cur_quoted {
                raw_toks.push((trimmed.to_string(), cur_quoted));
            }
            cur.clear();
            cur_quoted = false;
        } else {
            cur.push(ch);
        }
    }
    let tail = if cur_quoted { cur.as_str() } else { cur.trim().trim_end_matches(',') };
    if !tail.is_empty() || cur_quoted {
        raw_toks.push((tail.to_string(), cur_quoted));
    }

    let param_defs: Vec<(String, String)> = params
        .iter()
        .map(|pspec| match pspec.split_once('=') {
            Some((k, d)) => (k.trim().to_string(), d.trim().to_string()),
            None => (pspec.clone(), String::new()),
        })
        .collect();
    let is_param_name = |k: &str| param_defs.iter().any(|(pn, _)| pn == k);

    // Pre-pass: if no spaces at all (`call m a,b,c` / `m(a,b,mat=gold)`), or an unquoted token
    // mixes positional and `param=val` via commas, split on top-level commas first.
    let mut pre_toks: Vec<(String, bool)> = Vec::with_capacity(raw_toks.len());
    for (tok, quoted) in raw_toks {
        if !quoted && tok.contains(',') && params.len() > 1 {
            let parts = split_top_level_commas(&tok);
            let has_named_part = parts.iter().any(|p| {
                p.trim()
                    .split_once('=')
                    .map(|(k, _)| is_param_name(k.trim()))
                    .unwrap_or(false)
            });
            if (!saw_ws && !tok.starts_with('@') && !tok.contains(';') && !tok.contains('|')) || has_named_part {
                for p in parts {
                    let pt = p.trim();
                    if !pt.is_empty() {
                        pre_toks.push((pt.to_string(), false));
                    }
                }
                continue;
            }
        }
        pre_toks.push((tok, quoted));
    }

    // Separate named `param=val` overrides from raw positional tokens
    let mut named: BTreeMap<String, String> = BTreeMap::new();
    let mut raw_pos: Vec<(String, bool)> = Vec::new();
    for (tok, quoted) in pre_toks {
        if !quoted {
            if let Some((k, v)) = tok.split_once('=') {
                if is_param_name(k.trim()) {
                    named.insert(k.trim().to_string(), v.trim().to_string());
                    continue;
                }
            }
        }
        raw_pos.push((tok, quoted));
    }

    // Expand mixed whitespace+comma calls (`mi_macro id x,y,z rx,ry,rz sc mat`) when positional
    // tokens are fewer than unbound params and comma expansion matches or approaches target slots.
    let unbound_total = param_defs.len().saturating_sub(named.len());
    let unbound_required = param_defs
        .iter()
        .filter(|(pn, def)| !named.contains_key(pn) && def.is_empty())
        .count();

    let mut positional: Vec<String> = Vec::with_capacity(unbound_total);
    if unbound_total > 1 && raw_pos.len() < unbound_total {
        let split_all_len: usize = raw_pos
            .iter()
            .map(|(t, q)| {
                if is_comma_splittable(t, *q) {
                    split_top_level_commas(t).len()
                } else {
                    1
                }
            })
            .sum();
        if split_all_len == unbound_total
            || (split_all_len <= unbound_total && split_all_len > raw_pos.len())
        {
            for (t, q) in raw_pos {
                if is_comma_splittable(&t, q) {
                    for p in split_top_level_commas(&t) {
                        positional.push(p.trim().to_string());
                    }
                } else {
                    positional.push(t);
                }
            }
        } else if raw_pos.len() < unbound_required {
            // Greedy fit when splitting everything would overshoot `unbound_total`
            let mut deficit = unbound_total - raw_pos.len();
            for (t, q) in raw_pos {
                if deficit > 0 && is_comma_splittable(&t, q) {
                    let parts = split_top_level_commas(&t);
                    let gain = parts.len().saturating_sub(1);
                    if gain > 0 && gain <= deficit {
                        deficit -= gain;
                        for p in parts {
                            positional.push(p.trim().to_string());
                        }
                        continue;
                    }
                }
                positional.push(t);
            }
        } else {
            positional = raw_pos.into_iter().map(|(t, _)| t).collect();
        }
    } else {
        positional = raw_pos.into_iter().map(|(t, _)| t).collect();
    }

    let required_total = param_defs.iter().filter(|(_, d)| d.is_empty()).count();
    let supplied_total = positional.len() + named.len();
    let warn = if positional.len() > unbound_total || supplied_total < required_total {
        let pnames: Vec<&str> = param_defs.iter().map(|(k, _)| k.as_str()).collect();
        let expected_str = if required_total == param_defs.len() {
            format!("{}", param_defs.len())
        } else {
            format!("{}..={}", required_total, param_defs.len())
        };
        Some(format!(
            "macro '{}' expects {} arg(s) ({}), got {}",
            macro_name,
            expected_str,
            pnames.join(", "),
            supplied_total
        ))
    } else {
        None
    };

    let mut out = Vec::with_capacity(param_defs.len());
    let mut pos_idx = 0usize;
    for (pname, def_val) in param_defs {
        let val = if let Some(nv) = named.get(&pname) {
            nv.clone()
        } else if pos_idx < positional.len() {
            let v = positional[pos_idx].clone();
            pos_idx += 1;
            v
        } else {
            def_val
        };
        out.push((pname, val));
    }
    (out, warn)
}

fn find_matching_brace(s: &str, open_idx: usize) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut depth = 0usize;
    let mut quote: Option<u8> = None;
    let mut i = open_idx;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q { quote = None; }
        } else if b == b'"' || b == b'\'' {
            quote = Some(b);
        } else if b == b'{' && !(i > 0 && bytes[i - 1] == b'$') {
            depth += 1;
        } else if b == b'}' && depth > 0 {
            depth -= 1;
            if depth == 0 { return Some(i); }
        }
        i += 1;
    }
    None
}

fn parse_if_block(s: &str) -> Option<(&str, &str, Option<&str>)> {
    let after_if = s.get(2..)?.trim_start();
    let lb = after_if.find('{')?;
    let cond = after_if[..lb].trim();
    let rb = find_matching_brace(after_if, lb)?;
    let then_body = &after_if[lb + 1..rb];
    let rest = after_if[rb + 1..].trim_start();
    let else_body = if rest.len() >= 4 && rest[..4].eq_ignore_ascii_case("else") {
        let after_else = rest[4..].trim_start();
        if let Some(elb) = after_else.find('{') {
            find_matching_brace(after_else, elb).map(|erb| &after_else[elb + 1..erb])
        } else {
            None
        }
    } else {
        None
    };
    Some((cond, then_body, else_body))
}

fn split_top_level_op<'a>(s: &'a str, op: &str) -> Vec<&'a str> {
    let mut parts = Vec::new();
    let bytes = s.as_bytes();
    let ob = op.as_bytes();
    let mut depth = 0usize;
    let mut start = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'(' | b'[' => { depth += 1; i += 1; }
            b')' | b']' => { depth = depth.saturating_sub(1); i += 1; }
            _ if depth == 0 && i + ob.len() <= bytes.len() && &bytes[i..i + ob.len()] == ob => {
                parts.push(&s[start..i]);
                i += ob.len();
                start = i;
            }
            _ => i += 1,
        }
    }
    parts.push(&s[start..]);
    parts
}

fn strip_outer_parens(s: &str) -> &str {
    let mut cur = s.trim();
    loop {
        if !(cur.starts_with('(') && cur.ends_with(')')) {
            return cur;
        }
        let bytes = cur.as_bytes();
        let mut depth = 0usize;
        let mut wraps_all = true;
        for (idx, &b) in bytes.iter().enumerate() {
            if b == b'(' { depth += 1; }
            else if b == b')' {
                depth = depth.saturating_sub(1);
                if depth == 0 && idx + 1 < bytes.len() {
                    wraps_all = false;
                    break;
                }
            }
        }
        if wraps_all {
            cur = cur[1..cur.len() - 1].trim();
        } else {
            return cur;
        }
    }
}

fn eval_condition(cond: &str) -> bool {
    let c = strip_outer_parens(cond);
    if c.is_empty() {
        return false;
    }
    // Lowest precedence: logical OR (`||`)
    let or_parts = split_top_level_op(c, "||");
    if or_parts.len() > 1 {
        return or_parts.iter().any(|p| eval_condition(p));
    }
    // Next precedence: logical AND (`&&`)
    let and_parts = split_top_level_op(c, "&&");
    if and_parts.len() > 1 {
        return and_parts.iter().all(|p| eval_condition(p));
    }
    // Unary logical NOT (`!expr`, avoiding `!=`)
    if let Some(rest) = c.strip_prefix('!') {
        if !rest.starts_with('=') {
            return !eval_condition(rest);
        }
    }
    for op in ["==", "!=", "<=", ">=", "<", ">"] {
        if let Some((lhs, rhs)) = c.split_once(op) {
            let ls = lhs.trim();
            let rs = rhs.trim();
            if let (Some(a), Some(b)) = (eval_math_str(ls), eval_math_str(rs)) {
                return match op {
                    "==" => (a - b).abs() < 1e-4,
                    "!=" => (a - b).abs() >= 1e-4,
                    "<=" => a <= b + 1e-4,
                    ">=" => a >= b - 1e-4,
                    "<" => a < b - 1e-4,
                    ">" => a > b + 1e-4,
                    _ => false,
                };
            }
            return match op {
                "==" => ls.eq_ignore_ascii_case(rs),
                "!=" => !ls.eq_ignore_ascii_case(rs),
                _ => false,
            };
        }
    }
    eval_math_str(c).map(|v| v.abs() > 1e-5).unwrap_or(false)
}

fn substitute_vars_bare_math(input: &str, vars: &BTreeMap<String, String>) -> String {
    let pass1 = substitute_vars(input, vars);
    if vars.is_empty() {
        return pass1;
    }
    let bytes = pass1.as_bytes();
    let mut out = String::with_capacity(pass1.len() + 16);
    let mut i = 0;
    while i < bytes.len() {
        let ch = bytes[i];
        if ch.is_ascii_alphabetic() || ch == b'_' {
            let start = i;
            let mut end = start + 1;
            while end < bytes.len() && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_') {
                end += 1;
            }
            let ident = &pass1[start..end];
            // Never replace math function calls (`sin(...)`, `cos(...)`, etc.) or hex/quoted strings
            let followed_by_lparen = pass1[end..].trim_start().starts_with('(');
            let is_math_const = ident.eq_ignore_ascii_case("pi") || ident.eq_ignore_ascii_case("tau");
            let prev_is_dot_or_hash = start > 0 && matches!(bytes[start - 1], b'.' | b'#');
            if !followed_by_lparen && !is_math_const && !prev_is_dot_or_hash {
                if let Some(val) = vars.get(ident) {
                    out.push_str(val);
                    i = end;
                    continue;
                }
            }
            out.push_str(ident);
            i = end;
            continue;
        }
        out.push(ch as char);
        i += 1;
    }
    out
}

fn substitute_vars(input: &str, vars: &BTreeMap<String, String>) -> String {
    if vars.is_empty() || !input.contains('$') {
        return input.to_string();
    }
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len() + 16);
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'$' {
            if i + 1 < bytes.len() && bytes[i + 1] == b'{' {
                if let Some(end_rel) = input[i + 2..].find('}') {
                    let key = &input[i + 2..i + 2 + end_rel];
                    if let Some(val) = vars.get(key) {
                        out.push_str(val);
                    } else {
                        out.push_str(&input[i..i + 3 + end_rel]);
                    }
                    i += 3 + end_rel;
                    continue;
                }
            }
            let start = i + 1;
            let mut end = start;
            while end < bytes.len() && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_') {
                end += 1;
            }
            if end > start {
                let key = &input[start..end];
                if let Some(val) = vars.get(key) {
                    out.push_str(val);
                    i = end;
                    continue;
                }
                // Longest prefix match ending before `_` (so `ms_$side_$j` resolves `$side` + `_` + `$j`!)
                let mut matched = None;
                for (bidx, bch) in key.char_indices().rev() {
                    if bch == '_' && bidx > 0 {
                        let pref = &key[..bidx];
                        if let Some(val) = vars.get(pref) {
                            matched = Some((bidx, val));
                            break;
                        }
                    }
                }
                if let Some((bidx, val)) = matched {
                    out.push_str(val);
                    i = start + bidx;
                    continue;
                }
            }
        }
        // UTF-8 safe character copy (preserves multibyte accents/symbols instead of corrupting via `bytes[i] as char`)
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}
