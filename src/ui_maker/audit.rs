// AI-First UI Layout Auditor (Overflow, Overlap, Off-Canvas, Contrast, Touch Targets) & 1:1 Reference Image Diff

use serde_json::{json, Value};

use crate::presets::get_preset_dsl;
use crate::textures::hex_to_rgb;

use super::compute_ui_dimensions;
use super::font::styled_text_width;
use super::img_decode::decode_png_rgba;
use super::render_ui_grid_png;
use super::types::{UiGridSpec, UiLayer};

fn rel_luminance(rgb: [u8; 3]) -> f32 {
    let lin = |c: u8| {
        let s = c as f32 / 255.0;
        if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2])
}

fn contrast_ratio(a: [u8; 3], b: [u8; 3]) -> f32 {
    let la = rel_luminance(a);
    let lb = rel_luminance(b);
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

fn contains_layer(outer: &UiLayer, inner: &UiLayer) -> bool {
    let ox2 = outer.x + outer.w;
    let oy2 = outer.y + outer.h;
    let ix2 = inner.x + inner.w;
    let iy2 = inner.y + inner.h;
    let inter_w = (ox2.min(ix2) - outer.x.max(inner.x)).max(0);
    let inter_h = (oy2.min(iy2) - outer.y.max(inner.y)).max(0);
    let inner_area = (inner.w * inner.h).max(1) as f32;
    (inter_w * inter_h) as f32 / inner_area >= 0.72
}

/// Audits a `UiGridSpec` for visual/ergonomic defects and returns exact `ui_exec` patch hints.
pub fn audit_ui_spec(spec: &UiGridSpec) -> Value {
    let (cw, ch) = compute_ui_dimensions(spec);
    let (cwi, chi) = (cw as i32, ch as i32);
    let is_mobile = spec.format.as_deref().map(|f| f.contains("mobile")).unwrap_or(false);

    let mut issues: Vec<Value> = Vec::new();
    let mut fix_hints: Vec<String> = Vec::new();

    for l in &spec.layers {
        if !l.visible { continue; }

        // 1. Off-canvas clipping check
        if l.x < 0 || l.y < 0 || l.x + l.w > cwi || l.y + l.h > chi {
            let nx = l.x.clamp(0, (cwi - l.w).max(0));
            let ny = l.y.clamp(0, (chi - l.h).max(0));
            let nw = l.w.min(cwi);
            let nh = l.h.min(chi);
            issues.push(json!({
                "kind": "off_canvas", "id": l.id,
                "rect": [l.x, l.y, l.w, l.h], "canvas": [cw, ch]
            }));
            fix_hints.push(format!("patch {} rect={},{},{},{}", l.id, nx, ny, nw, nh));
        }

        // 2. Text overflow check
        if !l.text.is_empty() && matches!(l.kind.as_str(), "button" | "badge" | "panel" | "input" | "tooltip" | "dialogue") {
            let sc = l.font_scale.clamp(1, 6) as i32;
            let max_line_w = l.text.split('\n').map(|ln| styled_text_width(ln, sc, &l.font_style)).max().unwrap_or(0);
            let pad = if l.icon.is_empty() { 20 } else { 52 };
            if max_line_w + pad > l.w {
                issues.push(json!({
                    "kind": "text_overflow", "id": l.id,
                    "text": l.text, "needed_w": max_line_w + pad, "actual_w": l.w
                }));
                let target_sc = (sc - 1).max(1);
                fix_hints.push(format!("patch {} w={} # or scale={}", l.id, max_line_w + pad + 8, target_sc));
            }
        }

        // 3. Contrast check (fg vs bg)
        if !l.text.is_empty() && matches!(l.kind.as_str(), "button" | "badge" | "panel" | "input" | "tooltip" | "dialogue") {
            let fg = if l.fg.is_empty() { [255, 255, 255] } else { hex_to_rgb(&l.fg) };
            let bg = if l.bg_top.is_empty() { hex_to_rgb(&spec.theme.card_bg_top) } else { hex_to_rgb(&l.bg_top) };
            let ratio = contrast_ratio(fg, bg);
            if ratio < 2.6 && l.pattern != "rainbow" {
                let suggested = if rel_luminance(bg) > 0.5 { "#101620" } else { "#ffffff" };
                issues.push(json!({
                    "kind": "low_contrast", "id": l.id,
                    "ratio": (ratio * 100.0).round() / 100.0
                }));
                fix_hints.push(format!("patch {} fg={}", l.id, suggested));
            }
        }

        // 4. Mobile touch target check
        if is_mobile && matches!(l.kind.as_str(), "button" | "toggle" | "slot") && (l.w < 44 || l.h < 44) {
            issues.push(json!({
                "kind": "small_touch_target", "id": l.id, "size": [l.w, l.h], "min": [44, 44]
            }));
            fix_hints.push(format!("patch {} w={} h={}", l.id, l.w.max(48), l.h.max(48)));
        }

        // 5. Missing 3D preset validation
        if matches!(l.kind.as_str(), "icon3d" | "slot") {
            if let Some(ref p) = l.preset {
                if !p.is_empty() && get_preset_dsl(p).is_none() {
                    issues.push(json!({ "kind": "unknown_preset", "id": l.id, "preset": p }));
                    fix_hints.push(format!("patch {} preset=sword", l.id));
                }
            }
        }
    }

    // 6. Sibling overlap check (ignores background panels containing inner widgets)
    let interactive = |k: &str| matches!(k, "button" | "badge" | "bar" | "radial" | "slot" | "input" | "toggle" | "slider" | "skill_node");
    for i in 0..spec.layers.len() {
        let a = &spec.layers[i];
        if !a.visible || !interactive(&a.kind) { continue; }
        for j in (i + 1)..spec.layers.len() {
            let b = &spec.layers[j];
            if !b.visible || !interactive(&b.kind) { continue; }
            if contains_layer(a, b) || contains_layer(b, a) { continue; }
            let ix = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
            let iy = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
            if ix > 4 && iy > 4 {
                let min_area = ((a.w * a.h).min(b.w * b.h)).max(1) as f32;
                let ratio = (ix * iy) as f32 / min_area;
                if ratio > 0.22 {
                    issues.push(json!({
                        "kind": "overlap", "a": a.id, "b": b.id,
                        "overlap_pct": (ratio * 100.0).round()
                    }));
                    fix_hints.push(format!("move {} 0,{}", b.id, iy + 8));
                }
            }
        }
    }

    json!({
        "ok": issues.is_empty(),
        "canvas": [cw, ch],
        "format": spec.format,
        "layer_count": spec.layers.len(),
        "card_count": spec.cards.len(),
        "issue_count": issues.len(),
        "issues": issues,
        "fix_hints": fix_hints,
    })
}

/// Renders `spec` and compares pixel similarity (overall + TL/TR/BL/BR quadrants) against a reference PNG.
pub fn diff_ui_vs_ref(spec: &UiGridSpec, ref_png_path: &str) -> Result<Value, String> {
    let ref_bytes = std::fs::read(ref_png_path).map_err(|e| format!("Failed reading {}: {}", ref_png_path, e))?;
    let (rw, rh, ref_rgba) = decode_png_rgba(&ref_bytes).ok_or_else(|| "Reference file is not a valid PNG".to_string())?;
    let cur_png = render_ui_grid_png(spec);
    let (cw, ch, cur_rgba) = decode_png_rgba(&cur_png).ok_or_else(|| "Failed decoding rendered UI PNG".to_string())?;

    let mut sum_err = 0.0f64;
    let mut quad_err = [0.0f64; 4];
    let mut quad_cnt = [0u64; 4];

    for y in 0..rh {
        let cy = ((y as u64 * ch as u64) / rh.max(1) as u64).min(ch.saturating_sub(1) as u64) as u32;
        let qy = if y < rh / 2 { 0 } else { 2 };
        for x in 0..rw {
            let cx = ((x as u64 * cw as u64) / rw.max(1) as u64).min(cw.saturating_sub(1) as u64) as u32;
            let qi = qy + if x < rw / 2 { 0 } else { 1 };
            let ri = ((y * rw + x) * 4) as usize;
            let ci = ((cy * cw + cx) * 4) as usize;
            let dr = (ref_rgba[ri] as f64 - cur_rgba[ci] as f64).abs();
            let dg = (ref_rgba[ri + 1] as f64 - cur_rgba[ci + 1] as f64).abs();
            let db = (ref_rgba[ri + 2] as f64 - cur_rgba[ci + 2] as f64).abs();
            let e = (dr + dg + db) / (3.0 * 255.0);
            sum_err += e;
            quad_err[qi] += e;
            quad_cnt[qi] += 1;
        }
    }
    let total = (rw as u64 * rh as u64).max(1) as f64;
    let pct = |err: f64, cnt: f64| ((1.0 - err / cnt.max(1.0)).clamp(0.0, 1.0) * 1000.0).round() / 10.0;

    Ok(json!({
        "similarity_pct": pct(sum_err, total),
        "ref_size": [rw, rh],
        "render_size": [cw, ch],
        "quadrants": {
            "TL": pct(quad_err[0], quad_cnt[0] as f64),
            "TR": pct(quad_err[1], quad_cnt[1] as f64),
            "BL": pct(quad_err[2], quad_cnt[2] as f64),
            "BR": pct(quad_err[3], quad_cnt[3] as f64)
        }
    }))
}
