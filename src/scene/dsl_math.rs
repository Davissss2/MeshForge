// Inline Math Expression Evaluator for MeshForge Micro-DSL (0 external deps)
// Supports: +, -, *, /, %, unary +/-, (), sin, cos, tan, acos, asin, atan, atan2,
// sqrt, abs, min, max, clamp, floor, ceil, round, pow, lerp, deg, rad, rand, pi, tau.

use super::eval::fmt_f;

/// Fast check for whether a DSL statement might contain inline math functions, constants, or operators.
pub(super) fn line_needs_math_eval(s: &str) -> bool {
    if s.bytes().any(|b| matches!(b, b'%' | b'+' | b'*' | b'/' | b'(')) {
        return true;
    }
    if s.contains("--") {
        return true;
    }
    if s.as_bytes()
        .windows(2)
        .any(|w| (w[0].is_ascii_digit() || w[0] == b')') && w[1] == b'-')
    {
        return true;
    }
    contains_math_ident(s)
}

fn contains_math_ident(s: &str) -> bool {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_alphabetic() {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let w = &s[start..i];
            let prev_ok = start == 0 || !(bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_');
            if prev_ok && (w.eq_ignore_ascii_case("pi") || w.eq_ignore_ascii_case("tau")) {
                return true;
            }
        } else {
            i += 1;
        }
    }
    false
}

/// Evaluate pure math expressions inside comma/operator-separated numeric subfields (never alters IDs or hex).
pub(super) fn eval_line_tokens(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_quotes = false;
    let mut paren_depth = 0usize;
    let mut tok = String::new();
    let flush = |t: &mut String, dest: &mut String| {
        if t.is_empty() {
            return;
        }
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

pub(super) fn eval_token_exprs(tok: &str) -> String {
    // Fast skip if no math operators/functions/constants are present
    if !tok.bytes().any(|b| matches!(b, b'+' | b'*' | b'/' | b'%' | b'('))
        && !tok.contains("--")
        && !contains_math_ident(tok)
    {
        let has_infix_minus = tok
            .as_bytes()
            .windows(2)
            .any(|w| w[0].is_ascii_digit() && w[1] == b'-');
        if !has_infix_minus {
            return tok.to_string();
        }
    }
    // Preserve prefixes like `@`, `key=`
    if let Some(rest) = tok.strip_prefix('@') {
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
        // Keep anchor prefix like `@body.top+0,0.2,0` or `@body.frac(fx,fy,fz)` intact
        if let Some(dot_idx) = rest.find('.') {
            let head = &rest[..dot_idx];
            if !head.is_empty()
                && (head.as_bytes()[0].is_ascii_alphabetic() || head.starts_with('_'))
                && head.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && !is_math_func_or_const(head)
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
        // Support `@socket+dx,dy,dz` / `@socket-dx,dy,dz` (skip if head is a math constant like `pi`/`tau`!)
        if !rest.is_empty() && (rest.as_bytes()[0].is_ascii_alphabetic() || rest.starts_with('_')) {
            if let Some(op_pos) = find_top_level_sign(rest) {
                let head = &rest[..op_pos];
                if !is_math_func_or_const(head)
                    && head.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == ':')
                {
                    let sign = &rest[op_pos..op_pos + 1];
                    let off = eval_csv_math(&rest[op_pos + 1..]);
                    return format!("@{}{}{}", head, sign, off);
                }
            }
        }
        // Support `@(x,y,z)` coordinate tuples
        if rest.starts_with('(')
            && rest.ends_with(')')
            && find_matching_paren(&rest[1..]) == Some(rest.len() - 2)
        {
            let inner = &rest[1..rest.len() - 1];
            if split_top_level_commas(inner).len() >= 2 {
                return format!("@{}", eval_csv_math(inner));
            }
        }
        return format!("@{}", eval_csv_math(rest));
    }
    if let Some((k, v)) = tok.split_once('=') {
        if !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.') {
            return format!("{}={}", k, eval_csv_math(v));
        }
    }
    if tok.contains('|') {
        return tok.split('|').map(eval_pipe_piece).collect::<Vec<_>>().join("|");
    }
    eval_csv_math(tok)
}

fn is_math_func_or_const(s: &str) -> bool {
    matches!(
        s.to_ascii_lowercase().as_str(),
        "pi" | "tau"
            | "sin" | "cos" | "tan"
            | "asin" | "acos" | "atan" | "atan2"
            | "sqrt" | "abs" | "min" | "max" | "clamp"
            | "floor" | "ceil" | "round" | "pow" | "lerp"
            | "deg" | "rad" | "rand"
    )
}

pub(super) fn find_matching_paren(after_open: &str) -> Option<usize> {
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

pub(super) fn split_top_level_commas(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (i, ch) in s.char_indices() {
        match ch {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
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
    if s.is_empty() || s.starts_with('#') {
        return false;
    }
    if s.eq_ignore_ascii_case("pi") || s.eq_ignore_ascii_case("tau") {
        return true;
    }
    if s.contains('+') || s.contains('*') || s.contains('/') || s.contains('%') || s.contains('(') {
        return true;
    }
    s.as_bytes()
        .windows(2)
        .any(|w| (w[0].is_ascii_digit() || w[0] == b')') && w[1] == b'-')
}

// Recursive-descent float evaluator:
// +, -, *, /, %, unary +/-, (), pi, tau,
// sin, cos, tan, asin, acos, atan, atan2, abs, sqrt, rad, deg,
// floor, ceil, round, min, max, clamp, pow, lerp, rand
struct MathParser<'a> {
    s: &'a [u8],
    p: usize,
}

impl<'a> MathParser<'a> {
    fn skip_ws(&mut self) {
        while self.p < self.s.len() && self.s[self.p].is_ascii_whitespace() {
            self.p += 1;
        }
    }
    fn parse_expr(&mut self) -> Option<f32> {
        let mut lhs = self.parse_term()?;
        loop {
            self.skip_ws();
            if self.p >= self.s.len() {
                break;
            }
            match self.s[self.p] {
                b'+' => {
                    self.p += 1;
                    lhs += self.parse_term()?;
                }
                b'-' => {
                    self.p += 1;
                    lhs -= self.parse_term()?;
                }
                _ => break,
            }
        }
        Some(lhs)
    }
    fn parse_term(&mut self) -> Option<f32> {
        let mut lhs = self.parse_unary()?;
        loop {
            self.skip_ws();
            if self.p >= self.s.len() {
                break;
            }
            match self.s[self.p] {
                b'*' => {
                    self.p += 1;
                    lhs *= self.parse_unary()?;
                }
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
        if self.p >= self.s.len() {
            return None;
        }
        if self.s[self.p] == b'(' {
            self.p += 1;
            let v = self.parse_expr()?;
            self.skip_ws();
            if self.p < self.s.len() && self.s[self.p] == b')' {
                self.p += 1;
                Some(v)
            } else {
                None
            }
        } else if self.s[self.p].is_ascii_alphabetic() {
            let start = self.p;
            while self.p < self.s.len() && (self.s[self.p].is_ascii_alphanumeric() || self.s[self.p] == b'_') {
                self.p += 1;
            }
            let name = std::str::from_utf8(&self.s[start..self.p]).ok()?;
            if name.eq_ignore_ascii_case("pi") {
                return Some(std::f32::consts::PI);
            }
            if name.eq_ignore_ascii_case("tau") {
                return Some(std::f32::consts::TAU);
            }
            self.skip_ws();
            if self.p >= self.s.len() || self.s[self.p] != b'(' {
                return None;
            }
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
            if self.p >= self.s.len() || self.s[self.p] != b')' {
                return None;
            }
            self.p += 1;
            match name.to_ascii_lowercase().as_str() {
                "sin" if args.len() == 1 => Some(args[0].sin()),
                "cos" if args.len() == 1 => Some(args[0].cos()),
                "tan" if args.len() == 1 => Some(args[0].tan()),
                "acos" if args.len() == 1 => Some(args[0].clamp(-1.0, 1.0).acos()),
                "asin" if args.len() == 1 => Some(args[0].clamp(-1.0, 1.0).asin()),
                "atan" if args.len() == 1 => Some(args[0].atan()),
                "atan2" if args.len() == 2 => Some(args[0].atan2(args[1])),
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
                "clamp" if args.len() == 3 => {
                    Some(args[0].clamp(args[1].min(args[2]), args[1].max(args[2])))
                }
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
            if self.p == start {
                return None;
            }
            std::str::from_utf8(&self.s[start..self.p]).ok()?.parse::<f32>().ok()
        }
    }
}

pub fn eval_math_str(expr: &str) -> Option<f32> {
    let mut p = MathParser {
        s: expr.trim().as_bytes(),
        p: 0,
    };
    let v = p.parse_expr()?;
    p.skip_ws();
    if p.p == p.s.len() && v.is_finite() {
        Some(v)
    } else {
        None
    }
}
