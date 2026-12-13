// Compact DSL Preprocessor: `let`, `repeat N [var] { ... }`, `macro name [p1,p2] { ... }`, `call name ...`
// Plus safe inline math evaluation (`$i*0.3+1`, `sin($t*6.28)`, etc.) with zero crate deps.

use std::collections::BTreeMap;

use super::eval::fmt_f;
use super::types::DslMacroDef;

const MAX_REPEAT: usize = 256;
const MAX_DEPTH: usize = 8;
const MAX_EXPANDED_LINES: usize = 4096;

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
pub(super) fn expand_dsl_with_env(
    script: &str,
    vars: &mut BTreeMap<String, String>,
    macros: &mut BTreeMap<String, DslMacroDef>,
) -> (Vec<String>, bool) {
    let mut out: Vec<String> = Vec::new();
    let mut truncated = false;
    expand_block(script, vars, macros, &mut out, 0, &mut truncated);
    (out, truncated)
}

fn expand_block(
    script: &str,
    vars: &mut BTreeMap<String, String>,
    macros: &mut BTreeMap<String, DslMacroDef>,
    out: &mut Vec<String>,
    depth: usize,
    truncated: &mut bool,
) {
    if depth > MAX_DEPTH || out.len() >= MAX_EXPANDED_LINES {
        if out.len() >= MAX_EXPANDED_LINES {
            *truncated = true;
        }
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

        // Reset persistent vars/macros on top-level `clear`/`reset`
        if depth == 0 && (lower_head == "clear" || lower_head == "reset") {
            vars.clear();
            macros.clear();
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
                            .split(|c: char| c.is_whitespace() || c == ',' || c == '(' || c == ')')
                            .map(|p| p.trim().trim_start_matches('$').to_string())
                            .filter(|p| !p.is_empty())
                            .collect();
                        macros.insert(mname_raw.to_lowercase(), DslMacroDef { params, body });
                    }
                    continue;
                }
            }
        }

        // `if <cond> { body } [else { else_body }]`
        if lower_head == "if" {
            if let Some((cond_raw, then_body, else_body)) = parse_if_block(s) {
                let cond_sub = substitute_vars(cond_raw, vars);
                if eval_condition(&cond_sub) {
                    expand_block(then_body, vars, macros, out, depth + 1, truncated);
                } else if let Some(eb) = else_body {
                    expand_block(eb, vars, macros, out, depth + 1, truncated);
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
                        .map(|v| v.trim_start_matches('$').to_string())
                        .filter(|v| !v.is_empty())
                        .unwrap_or_else(|| "i".to_string());
                    let prev_i = vars.get(&var_name).cloned();
                    let prev_t = vars.get("t").cloned();
                    let denom = if count > 1 { (count - 1) as f32 } else { 1.0 };
                    for idx in 0..count {
                        if out.len() >= MAX_EXPANDED_LINES { *truncated = true; break; }
                        vars.insert(var_name.clone(), idx.to_string());
                        vars.insert("t".to_string(), fmt_f(idx as f32 / denom));
                        expand_block(body, vars, macros, out, depth + 1, truncated);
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

        // `call <macroName> [args...]` (supports space-sep, comma-sep `a,b,c`, `name(a,b)`, and `param=val`)
        if lower_head == "call" {
            let expanded_line = eval_line_tokens(&substitute_vars(s, vars));
            let after_call = expanded_line.get(4..).unwrap_or("").trim();
            let (mname_raw, raw_args) = split_macro_call_head(after_call);
            if let Some(mdef) = macros.get(&mname_raw.to_lowercase()).cloned() {
                let bound_args = parse_macro_call_args(raw_args, &mdef.params);
                let mut saved: Vec<(String, Option<String>)> = Vec::new();
                for (pname, arg_val) in bound_args {
                    saved.push((pname.clone(), vars.get(&pname).cloned()));
                    vars.insert(pname, arg_val);
                }
                expand_block(&mdef.body, vars, macros, out, depth + 1, truncated);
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
            let expanded_line = eval_line_tokens(&substitute_vars(s, vars));
            let (_, raw_args) = split_macro_call_head(&expanded_line);
            let bound_args = parse_macro_call_args(raw_args, &mdef.params);
            let mut saved: Vec<(String, Option<String>)> = Vec::new();
            for (pname, arg_val) in bound_args {
                saved.push((pname.clone(), vars.get(&pname).cloned()));
                vars.insert(pname, arg_val);
            }
            expand_block(&mdef.body, vars, macros, out, depth + 1, truncated);
            for (pname, old) in saved {
                match old {
                    Some(v) => { vars.insert(pname, v); }
                    None => { vars.remove(&pname); }
                }
            }
            continue;
        }

        // Normal DSL statement: substitute $vars and evaluate inline math sub-expressions
        if vars.is_empty()
            && !s.contains('%')
            && !s.contains("sin(")
            && !s.contains("cos(")
            && !s.contains("tan(")
            && !s.contains("sqrt(")
            && !s.contains("abs(")
            && !s.contains("rad(")
            && !s.contains("deg(")
            && !s.contains("min(")
            && !s.contains("max(")
            && !s.contains("clamp(")
            && !s.contains("floor(")
            && !s.contains("ceil(")
            && !s.contains("round(")
            && !s.contains("pow(")
            && !s.contains("lerp(")
            && !s.contains("rand(")
        {
            out.push(s.to_string());
        } else {
            let sub = substitute_vars(s, vars);
            out.push(eval_line_tokens(&sub));
        }
    }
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

fn parse_macro_call_args(raw_args: &str, params: &[String]) -> Vec<(String, String)> {
    let mut raw_toks: Vec<String> = Vec::new();
    let mut cur = String::new();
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
        } else if ch == '(' || ch == '[' {
            depth += 1;
            cur.push(ch);
        } else if (ch == ')' || ch == ']') && depth > 0 {
            depth -= 1;
            cur.push(ch);
        } else if ch.is_whitespace() && depth == 0 {
            saw_ws = true;
            let trimmed = cur.trim().trim_end_matches(',');
            if !trimmed.is_empty() {
                raw_toks.push(trimmed.to_string());
            }
            cur.clear();
        } else {
            cur.push(ch);
        }
    }
    let tail = cur.trim().trim_end_matches(',');
    if !tail.is_empty() {
        raw_toks.push(tail.to_string());
    }

    // If caller wrote comma-separated args with no spaces (`call build_leg l,1,thigh_l_p`),
    // or passed fewer tokens than params with top-level commas, expand comma-separated tokens cleanly.
    let mut args: Vec<String> = Vec::new();
    if params.len() > 1 && raw_toks.len() < params.len() {
        for tok in raw_toks {
            if !saw_ws && tok.contains(',') && !tok.contains('=') {
                for p in split_top_level_commas(&tok) {
                    args.push(p.trim().to_string());
                }
            } else if raw_toks_expandable(&tok, params.len()) {
                for p in split_top_level_commas(&tok) {
                    args.push(p.trim().to_string());
                }
            } else {
                args.push(tok);
            }
        }
    } else {
        args = raw_toks;
    }

    // Separate optional `param=val` named overrides from positional args
    let param_defs: Vec<(String, String)> = params
        .iter()
        .map(|pspec| match pspec.split_once('=') {
            Some((k, d)) => (k.trim().to_string(), d.trim().to_string()),
            None => (pspec.clone(), String::new()),
        })
        .collect();
    let mut named: BTreeMap<String, String> = BTreeMap::new();
    let mut positional: Vec<String> = Vec::new();
    for a in args {
        if let Some((k, v)) = a.split_once('=') {
            if param_defs.iter().any(|(pn, _)| pn == k) {
                named.insert(k.to_string(), v.to_string());
                continue;
            }
        }
        positional.push(a);
    }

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
    out
}

fn raw_toks_expandable(tok: &str, param_count: usize) -> bool {
    if !tok.contains(',') || tok.contains('=') || tok.starts_with('@') || tok.contains(';') || tok.contains('|') {
        return false;
    }
    let parts = split_top_level_commas(tok);
    parts.len() == param_count || parts.iter().any(|p| p.trim().chars().any(|c| c.is_ascii_alphabetic()))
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
    let cond = after_if[..lb].trim().trim_start_matches('(').trim_end_matches(')').trim();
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

fn eval_condition(cond: &str) -> bool {
    let c = cond.trim().trim_start_matches('(').trim_end_matches(')').trim();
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

/// Evaluate pure math expressions inside comma/operator-separated numeric subfields (never alters IDs or hex).
fn eval_line_tokens(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_quotes = false;
    let mut paren_depth = 0usize;
    let mut tok = String::new();
    let flush = |t: &mut String, dest: &mut String| {
        if t.is_empty() { return; }
        dest.push_str(&eval_token_exprs(t));
        t.clear();
    };
    for ch in line.chars() {
        if ch == '"' {
            flush(&mut tok, &mut out);
            in_quotes = !in_quotes;
            out.push('"');
        } else if !in_quotes && ch == '(' {
            paren_depth += 1;
            tok.push(ch);
        } else if !in_quotes && ch == ')' && paren_depth > 0 {
            paren_depth -= 1;
            tok.push(ch);
        } else if ch.is_whitespace() && !in_quotes && paren_depth == 0 {
            flush(&mut tok, &mut out);
            out.push(ch);
        } else {
            tok.push(ch);
        }
    }
    flush(&mut tok, &mut out);
    out
}

fn eval_token_exprs(tok: &str) -> String {
    // Fast skip if no math operators/functions are present
    if !tok.bytes().any(|b| matches!(b, b'+' | b'*' | b'/' | b'%' | b'(')) && !tok.contains("--") {
        // Also check infix '-' like "1-0.5"
        let has_infix_minus = tok.as_bytes().windows(2).any(|w| w[0].is_ascii_digit() && w[1] == b'-');
        if !has_infix_minus {
            return tok.to_string();
        }
    }
    // Preserve prefixes like `@`, `key=`
    if let Some(rest) = tok.strip_prefix('@') {
        // Support inline math inside `@surf(obj, nx,ny,nz[,off])` and `@bone(rig:bone[,dx,dy,dz])`
        for fn_name in ["surf(", "bone("] {
            if let Some(inner) = rest.strip_prefix(fn_name).and_then(|r| r.strip_suffix(')')) {
                let parts = split_top_level_commas(inner);
                if parts.len() >= 2 {
                    let mut out_parts = Vec::with_capacity(parts.len());
                    out_parts.push(parts[0].trim().to_string());
                    for p in &parts[1..] {
                        out_parts.push(eval_csv_math(p.trim()));
                    }
                    return format!("@{}{})", fn_name, out_parts.join(","));
                }
                return tok.to_string();
            }
        }
        // Keep anchor prefix like `@body.top+0,0.2,0` or `@body.frac(fx,fy,fz)` intact (object ID must start with letter or '_')
        if let Some(dot_idx) = rest.find('.') {
            let head = &rest[..dot_idx];
            if !head.is_empty()
                && (head.as_bytes()[0].is_ascii_alphabetic() || head.starts_with('_'))
                && head.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            {
                let after = &rest[dot_idx + 1..];
                if let Some(frac_rest) = after.strip_prefix("frac(") {
                    if let Some(close_idx) = find_matching_paren(frac_rest) {
                        let inner = &frac_rest[..close_idx];
                        let tail = &frac_rest[close_idx + 1..];
                        let eval_inner = eval_csv_math(inner);
                        if let Some(off) = tail.strip_prefix('+') {
                            return format!("@{}.frac({})+{}", head, eval_inner, eval_csv_math(off));
                        } else if let Some(off) = tail.strip_prefix('-') {
                            return format!("@{}.frac({})-{}", head, eval_inner, eval_csv_math(off));
                        }
                        return format!("@{}.frac({}){}", head, eval_inner, tail);
                    }
                }
                if let Some(op_pos) = find_top_level_sign(&rest[dot_idx..]) {
                    let split_at = dot_idx + op_pos;
                    let sign = &rest[split_at..split_at + 1];
                    let off = eval_csv_math(&rest[split_at + 1..]);
                    return format!("@{}{}{}", &rest[..split_at], sign, off);
                }
                return tok.to_string();
            }
        }
        // Support `@socket+dx,dy,dz` / `@socket-dx,dy,dz`
        if !rest.is_empty()
            && (rest.as_bytes()[0].is_ascii_alphabetic() || rest.starts_with('_'))
        {
            if let Some(op_pos) = find_top_level_sign(rest) {
                let head = &rest[..op_pos];
                if head.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == ':') {
                    let sign = &rest[op_pos..op_pos + 1];
                    let off = eval_csv_math(&rest[op_pos + 1..]);
                    return format!("@{}{}{}", head, sign, off);
                }
            }
        }
        // Support `@(x,y,z)` coordinate tuples (including inline math like `@($x+1,2,3)`)
        if rest.starts_with('(') && rest.ends_with(')') && find_matching_paren(&rest[1..]) == Some(rest.len() - 2) {
            let inner = &rest[1..rest.len() - 1];
            if split_top_level_commas(inner).len() >= 2 {
                return format!("@{}", eval_csv_math(inner));
            }
        }
        return format!("@{}", eval_csv_math(rest));
    }
    if let Some((k, v)) = tok.split_once('=') {
        if !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return format!("{}={}", k, eval_csv_math(v));
        }
    }
    if tok.contains('|') {
        return tok.split('|').map(eval_pipe_piece).collect::<Vec<_>>().join("|");
    }
    eval_csv_math(tok)
}

fn find_matching_paren(after_open: &str) -> Option<usize> {
    let mut depth = 1usize;
    for (i, ch) in after_open.char_indices() {
        if ch == '(' {
            depth += 1;
        } else if ch == ')' {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
    }
    None
}

fn find_top_level_sign(s: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (i, ch) in s.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            '+' | '-' if depth == 0 && i > 0 => return Some(i),
            _ => {}
        }
    }
    None
}

fn split_top_level_commas(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (i, ch) in s.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                out.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&s[start..]);
    out
}

fn eval_pipe_piece(piece: &str) -> String {
    if let Some((head, tail)) = piece.rsplit_once(':') {
        return format!("{}:{}", head, eval_csv_math(tail));
    }
    eval_csv_math(piece)
}

fn eval_csv_math(s: &str) -> String {
    if s.contains(';') {
        return s.split(';').map(eval_csv_math).collect::<Vec<_>>().join(";");
    }
    split_top_level_commas(s)
        .into_iter()
        .map(|part| {
            let tr = part.trim();
            if has_math_op(tr) {
                eval_math_str(tr).map(fmt_f).unwrap_or_else(|| part.to_string())
            } else {
                part.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn has_math_op(s: &str) -> bool {
    if s.is_empty() || s.starts_with('#') { return false; }
    if s.contains('+') || s.contains('*') || s.contains('/') || s.contains('%') || s.contains('(') { return true; }
    s.as_bytes().windows(2).any(|w| (w[0].is_ascii_digit() || w[0] == b')') && w[1] == b'-')
}

// Minimal recursive-descent float evaluator: +, -, *, /, %, unary -, (), sin, cos, tan, abs, sqrt, rad, deg, floor, ceil, round, min, max, clamp, pow, lerp
struct MathParser<'a> {
    s: &'a [u8],
    p: usize,
}

impl<'a> MathParser<'a> {
    fn skip_ws(&mut self) {
        while self.p < self.s.len() && self.s[self.p].is_ascii_whitespace() { self.p += 1; }
    }
    fn parse_expr(&mut self) -> Option<f32> {
        let mut lhs = self.parse_term()?;
        loop {
            self.skip_ws();
            if self.p >= self.s.len() { break; }
            match self.s[self.p] {
                b'+' => { self.p += 1; lhs += self.parse_term()?; }
                b'-' => { self.p += 1; lhs -= self.parse_term()?; }
                _ => break,
            }
        }
        Some(lhs)
    }
    fn parse_term(&mut self) -> Option<f32> {
        let mut lhs = self.parse_unary()?;
        loop {
            self.skip_ws();
            if self.p >= self.s.len() { break; }
            match self.s[self.p] {
                b'*' => { self.p += 1; lhs *= self.parse_unary()?; }
                b'/' => {
                    self.p += 1;
                    let rhs = self.parse_unary()?;
                    lhs = if rhs.abs() > 1e-8 { lhs / rhs } else { 0.0 };
                }
                b'%' => {
                    self.p += 1;
                    let rhs = self.parse_unary()?;
                    lhs = if rhs.abs() > 1e-8 { lhs % rhs } else { 0.0 };
                }
                _ => break,
            }
        }
        Some(lhs)
    }
    fn parse_unary(&mut self) -> Option<f32> {
        self.skip_ws();
        if self.p < self.s.len() && self.s[self.p] == b'-' {
            self.p += 1;
            return Some(-self.parse_unary()?);
        }
        if self.p < self.s.len() && self.s[self.p] == b'+' {
            self.p += 1;
            return self.parse_unary();
        }
        self.parse_primary()
    }
    fn parse_primary(&mut self) -> Option<f32> {
        self.skip_ws();
        if self.p >= self.s.len() { return None; }
        if self.s[self.p] == b'(' {
            self.p += 1;
            let v = self.parse_expr()?;
            self.skip_ws();
            if self.p < self.s.len() && self.s[self.p] == b')' { self.p += 1; Some(v) } else { None }
        } else if self.s[self.p].is_ascii_alphabetic() {
            let start = self.p;
            while self.p < self.s.len() && self.s[self.p].is_ascii_alphabetic() { self.p += 1; }
            let name = std::str::from_utf8(&self.s[start..self.p]).ok()?;
            if name.eq_ignore_ascii_case("pi") { return Some(std::f32::consts::PI); }
            if name.eq_ignore_ascii_case("tau") { return Some(std::f32::consts::TAU); }
            self.skip_ws();
            if self.p >= self.s.len() || self.s[self.p] != b'(' { return None; }
            self.p += 1;
            let mut args = vec![self.parse_expr()?];
            loop {
                self.skip_ws();
                if self.p < self.s.len() && self.s[self.p] == b',' {
                    self.p += 1;
                    args.push(self.parse_expr()?);
                } else {
                    break;
                }
            }
            self.skip_ws();
            if self.p >= self.s.len() || self.s[self.p] != b')' { return None; }
            self.p += 1;
            match name.to_lowercase().as_str() {
                "sin" if args.len() == 1 => Some(args[0].sin()),
                "cos" if args.len() == 1 => Some(args[0].cos()),
                "tan" if args.len() == 1 => Some(args[0].tan()),
                "abs" if args.len() == 1 => Some(args[0].abs()),
                "sqrt" if args.len() == 1 => Some(args[0].max(0.0).sqrt()),
                "rad" if args.len() == 1 => Some(args[0].to_radians()),
                "deg" if args.len() == 1 => Some(args[0].to_degrees()),
                "floor" if args.len() == 1 => Some(args[0].floor()),
                "ceil" if args.len() == 1 => Some(args[0].ceil()),
                "round" if args.len() == 1 => Some(args[0].round()),
                "min" if args.len() >= 2 => Some(args.into_iter().fold(f32::INFINITY, f32::min)),
                "max" if args.len() >= 2 => Some(args.into_iter().fold(f32::NEG_INFINITY, f32::max)),
                "pow" if args.len() == 2 => Some(args[0].powf(args[1])),
                "clamp" if args.len() == 3 => Some(args[0].clamp(args[1].min(args[2]), args[1].max(args[2]))),
                "lerp" if args.len() == 3 => Some(args[0] + (args[1] - args[0]) * args[2]),
                "rand" if !args.is_empty() && args.len() <= 2 => {
                    let i_bits = (args[0].round() as i64) as u64;
                    let seed_bits = (args.get(1).copied().unwrap_or(0.0).round() as i64) as u64;
                    let mix = |mut z: u64| -> u64 {
                        z = z.wrapping_add(0x9e3779b97f4a7c15);
                        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
                        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
                        z ^ (z >> 31)
                    };
                    let h = mix(i_bits ^ mix(seed_bits));
                    Some(((h >> 11) as f64 / (1u64 << 53) as f64) as f32)
                }
                _ => None,
            }
        } else {
            let start = self.p;
            while self.p < self.s.len() && (self.s[self.p].is_ascii_digit() || self.s[self.p] == b'.') {
                self.p += 1;
            }
            if self.p == start { return None; }
            std::str::from_utf8(&self.s[start..self.p]).ok()?.parse::<f32>().ok()
        }
    }
}

pub fn eval_math_str(expr: &str) -> Option<f32> {
    let mut p = MathParser { s: expr.trim().as_bytes(), p: 0 };
    let v = p.parse_expr()?;
    p.skip_ws();
    if p.p == p.s.len() && v.is_finite() { Some(v) } else { None }
}
