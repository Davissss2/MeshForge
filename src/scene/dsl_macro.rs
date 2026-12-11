// Compact DSL Preprocessor: `let`, `repeat N [var] { ... }`, `macro name [p1,p2] { ... }`, `call name ...`
// Plus safe inline math evaluation (`$i*0.3+1`, `sin($t*6.28)`, etc.) with zero crate deps.

use std::collections::HashMap;

use super::eval::fmt_f;

const MAX_REPEAT: usize = 256;
const MAX_DEPTH: usize = 6;
const MAX_EXPANDED_LINES: usize = 2048;

#[derive(Clone)]
struct MacroDef {
    params: Vec<String>,
    body: String,
}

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
        if quote_char.is_none() && brace_depth == 0 && ch == '#' && cur.trim().is_empty() {
            in_comment = true;
            cur.clear();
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
                        out.push(std::mem::take(&mut cur));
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
    let mut vars: HashMap<String, String> = HashMap::new();
    let mut macros: HashMap<String, MacroDef> = HashMap::new();
    let mut out: Vec<String> = Vec::new();
    let mut truncated = false;
    expand_block(script, &mut vars, &mut macros, &mut out, 0, &mut truncated);
    (out, truncated)
}

fn expand_block(
    script: &str,
    vars: &mut HashMap<String, String>,
    macros: &mut HashMap<String, MacroDef>,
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

        // `let x = expr` or `let x expr`
        if lower_head == "let" || lower_head == "var" {
            let rest = s[lower_head.len()..].trim();
            let (name, expr_raw) = if let Some((k, v)) = rest.split_once('=') {
                (k.trim(), v.trim())
            } else if let Some((k, v)) = rest.split_once(char::is_whitespace) {
                (k.trim(), v.trim())
            } else {
                continue;
            };
            let clean_name = name.trim_start_matches('$');
            if !clean_name.is_empty() {
                let sub = substitute_vars(expr_raw, vars);
                let val = eval_math_str(&sub).map(fmt_f).unwrap_or(sub);
                vars.insert(clean_name.to_string(), val);
            }
            continue;
        }

        // `macro name [p1,p2,...] { body }`
        if lower_head == "macro" || lower_head == "def" {
            if let (Some(lb), Some(rb)) = (s.find('{'), s.rfind('}')) {
                if rb > lb {
                    let header = s[lower_head.len()..lb].trim();
                    let body = s[lb + 1..rb].to_string();
                    let mut hparts = header.split_whitespace();
                    if let Some(mname) = hparts.next() {
                        let params: Vec<String> = hparts
                            .flat_map(|t| t.split(','))
                            .map(|p| p.trim().trim_start_matches('$').to_string())
                            .filter(|p| !p.is_empty())
                            .collect();
                        macros.insert(mname.to_lowercase(), MacroDef { params, body });
                    }
                    continue;
                }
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

        // `call <macroName> [args...]`
        if lower_head == "call" {
            let expanded_line = eval_line_tokens(&substitute_vars(s, vars));
            let toks = super::eval::tokenize(&expanded_line);
            if let Some(mname) = toks.get(1) {
                if let Some(mdef) = macros.get(&mname.to_lowercase()).cloned() {
                    let mut saved: Vec<(String, Option<String>)> = Vec::new();
                    for (pi, pname) in mdef.params.iter().enumerate() {
                        saved.push((pname.clone(), vars.get(pname).cloned()));
                        let arg_val = toks.get(2 + pi).cloned().unwrap_or_default();
                        vars.insert(pname.clone(), arg_val);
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
        }

        // Direct macro invocation shorthand if first word matches a defined macro
        if let Some(mdef) = macros.get(&lower_head).cloned() {
            let expanded_line = eval_line_tokens(&substitute_vars(s, vars));
            let toks = super::eval::tokenize(&expanded_line);
            let mut saved: Vec<(String, Option<String>)> = Vec::new();
            for (pi, pname) in mdef.params.iter().enumerate() {
                saved.push((pname.clone(), vars.get(pname).cloned()));
                let arg_val = toks.get(1 + pi).cloned().unwrap_or_default();
                vars.insert(pname.clone(), arg_val);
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
            && !s.contains("sin(")
            && !s.contains("cos(")
            && !s.contains("tan(")
            && !s.contains("sqrt(")
            && !s.contains("abs(")
            && !s.contains("rad(")
            && !s.contains("deg(")
        {
            out.push(s.to_string());
        } else {
            let sub = substitute_vars(s, vars);
            out.push(eval_line_tokens(&sub));
        }
    }
}

fn substitute_vars(input: &str, vars: &HashMap<String, String>) -> String {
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
        } else if ch.is_whitespace() && !in_quotes {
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
    if !tok.bytes().any(|b| matches!(b, b'+' | b'*' | b'/' | b'(')) && !tok.contains("--") {
        // Also check infix '-' like "1-0.5"
        let has_infix_minus = tok.as_bytes().windows(2).any(|w| w[0].is_ascii_digit() && w[1] == b'-');
        if !has_infix_minus {
            return tok.to_string();
        }
    }
    // Preserve prefixes like `@`, `key=`
    if let Some(rest) = tok.strip_prefix('@') {
        // Keep anchor prefix like `@body.top+0,0.2,0` intact before `+` (object ID must start with letter or '_', never a float like `@1.28*sin(...)`)
        if let Some(dot_idx) = rest.find('.') {
            let head = &rest[..dot_idx];
            if !head.is_empty()
                && (head.as_bytes()[0].is_ascii_alphabetic() || head.starts_with('_'))
            {
                if head.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    if let Some(op_pos) = rest[dot_idx..].find(|c| c == '+' || c == '-') {
                        let split_at = dot_idx + op_pos;
                        let sign = &rest[split_at..split_at + 1];
                        let off = eval_csv_math(&rest[split_at + 1..]);
                        return format!("@{}{}{}", &rest[..split_at], sign, off);
                    }
                    return tok.to_string();
                }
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
    s.split(',')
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
    if s.contains('+') || s.contains('*') || s.contains('/') || s.contains('(') { return true; }
    s.as_bytes().windows(2).any(|w| (w[0].is_ascii_digit() || w[0] == b')') && w[1] == b'-')
}

// Minimal recursive-descent float evaluator: +, -, *, /, unary -, (), sin, cos, tan, abs, sqrt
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
            let arg = self.parse_expr()?;
            self.skip_ws();
            if self.p >= self.s.len() || self.s[self.p] != b')' { return None; }
            self.p += 1;
            match name.to_lowercase().as_str() {
                "sin" => Some(arg.sin()),
                "cos" => Some(arg.cos()),
                "tan" => Some(arg.tan()),
                "abs" => Some(arg.abs()),
                "sqrt" => Some(arg.max(0.0).sqrt()),
                "rad" => Some(arg.to_radians()),
                "deg" => Some(arg.to_degrees()),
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
