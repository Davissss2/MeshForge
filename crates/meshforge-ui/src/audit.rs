// AI-First UI Layout Auditor (Overflow, Overlap, Off-Canvas, Contrast, Touch Targets) & 1:1 Reference Image Diff

use serde::Serialize;
use serde_json::{json, Value};

use meshforge_engine::presets::get_preset_dsl;
use meshforge_engine::textures::hex_to_rgb;

use super::compute_ui_dimensions;
use super::font::{styled_text_width_px, ttf_px_h};
use super::img_decode::decode_image_rgba;
use super::render_ui_grid_rgba;
use super::types::{UiGridSpec, UiLayer};

#[derive(Clone, Debug, Serialize)]
pub struct UiAuditIssue {
    pub kind: String,
    pub id: String,
    pub platform: String,
    pub detail: String,
    pub rect: [i32; 4],
    pub safe_rect: [i32; 4],
    pub fix_hint: String,
}

fn platform_safe_insets(platform: &str, cw: i32, ch: i32) -> Vec<(&'static str, (i32, i32, i32, i32))> {
    let p = platform.trim().to_lowercase();
    if p.is_empty() || p == "none" {
        return Vec::new();
    }
    let tv_x = (cw as f32 * 0.05).round() as i32;
    let tv_y = (ch as f32 * 0.05).round() as i32;
    let is_land = cw > ch;
    let rbx_top = if ch <= 450 { 44 } else { 58 };
    let mob_insets = if is_land { (44, rbx_top, 44, 21) } else { (0, rbx_top, 0, 34) };
    let mut out: Vec<(&'static str, (i32, i32, i32, i32))> = Vec::new();
    let mut push_one = |name: &str| match name.trim() {
        "roblox" | "rbx" | "pc" | "pc_16_9" | "desktop" => out.push(("roblox", (0, rbx_top, 0, 0))),
        "mobile" | "ios" | "android" | "phone" | "mobile_19_5_9" | "19.5:9" | "notch" => out.push(("mobile", mob_insets)),
        "tv" | "console" | "overscan" => out.push(("tv", (tv_x, tv_y, tv_x, tv_y))),
        "all" => {
            out.push(("roblox", (0, rbx_top, 0, 0)));
            out.push(("mobile", mob_insets));
            out.push(("tv", (tv_x, tv_y, tv_x, tv_y)));
        }
        _ => {}
    };
    for part in p.split([',', '+', '|']) {
        push_one(part);
    }
    out
}

fn is_backdrop_layer(l: &UiLayer, cw: i32, ch: i32) -> bool {
    let idl = l.id.to_lowercase();
    l.opacity <= 0.001
        || matches!(l.role.as_str(), "backdrop" | "fx" | "glow" | "chrome")
        || l.grad_angle <= -1.5
        || (l.kind == "panel" && (l.opacity < 0.55 || l.bg_alpha() < 0.55) && l.text.is_empty())
        || idl.starts_with("back_")
        || idl.starts_with("bg_")
        || idl.ends_with("_glow")
        || idl.contains("_aura")
        || (l.kind == "panel" && l.x <= 2 && l.y <= 2 && l.w >= cw - 4 && l.h >= ch - 4)
}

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

/// Returns unique characters in `text` likely to render as tofu `▯` in standard Roblox built-in fonts
/// (`Nunito`, `Montserrat`, `FredokaOne`, `BuilderSans`). Strips MeshForge rich-text tags first.
fn detect_unsupported_roblox_glyphs(text: &str) -> Vec<char> {
    let mut bad: Vec<char> = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '[' {
            let mut buf = String::new();
            let mut closed = false;
            while let Some(&nc) = chars.peek() {
                if nc == ']' {
                    chars.next();
                    closed = true;
                    break;
                }
                if buf.len() > 20 {
                    break;
                }
                buf.push(nc);
                chars.next();
            }
            if closed && (buf == "/" || buf.starts_with('#') || buf.starts_with("ico:")) {
                continue;
            }
        }
        let cp = ch as u32;
        let safe = ch == '\n'
            || ch == '\r'
            || ch == '\t'
            || (0x20..=0x7E).contains(&cp)
            || (0x00A0..=0x00FF).contains(&cp)
            || matches!(ch, '⏣' | '¤' | '€' | '–' | '—' | '‘' | '’' | '“' | '”' | '…' | '•' | '·');
        if !safe && !bad.contains(&ch) {
            bad.push(ch);
        }
    }
    bad
}

/// Audits a `UiGridSpec` for visual/ergonomic defects and returns exact `ui_exec` patch hints.
pub fn audit_ui_spec(spec: &UiGridSpec) -> Value {
    let mut resolved = spec.clone();
    super::layout::resolve_retained_layouts(&mut resolved);
    let spec = &resolved;
    let (cw, ch) = compute_ui_dimensions(spec);
    let (cwi, chi) = (cw as i32, ch as i32);
    let is_mobile = spec.format.as_deref().map(|f| f.contains("mobile")).unwrap_or(false)
        || (cw <= 960 && ch <= 540)
        || (cw <= 540 && ch <= 960);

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

        // 1b. Image aspect-ratio mismatch check (>3% diff between rect w/h and source PNG w/h when scale != stretch/tile/slice)
        if (l.kind == "image" || l.image_path.is_some())
            && l.slice_center.is_none()
            && !matches!(l.effective_image_scale(), "stretch" | "tile" | "slice")
            && l.w > 0
            && l.h > 0
        {
            if let Some(ref ipath) = l.image_path {
                if let Some((iw, ih)) = super::img_decode::probe_image_dimensions(ipath) {
                    let img_asp = iw as f32 / ih.max(1) as f32;
                    let rect_asp = l.w as f32 / l.h.max(1) as f32;
                    let rel_diff = (rect_asp - img_asp).abs() / img_asp.max(1e-5);
                    if rel_diff > 0.03 {
                        let fit_w = (l.h as f32 * img_asp).round().max(8.0) as i32;
                        let diff_pct = (rel_diff * 100.0).round() as i32;
                        issues.push(json!({
                            "kind": "image_aspect_mismatch",
                            "id": l.id,
                            "img_size": [iw, ih],
                            "rect": [l.x, l.y, l.w, l.h],
                            "img_aspect": (img_asp * 1000.0).round() / 1000.0,
                            "rect_aspect": (rect_asp * 1000.0).round() / 1000.0,
                            "diff_pct": diff_pct,
                            "detail": format!(
                                "Image '{}' rect {}x{} differs {}% from source {}x{} aspect ratio (scale={}); match rect aspect or use slice=l,t,r,b / scale=stretch.",
                                l.id, l.w, l.h, diff_pct, iw, ih, l.effective_image_scale()
                            )
                        }));
                        fix_hints.push(format!("patch {} w={} # or slice=24,24,24,24 / scale=stretch", l.id, fit_w));
                    }
                }
            }
        }

        // 2. Text overflow check (honors exact font_px when set, falls back to font_scale)
        if !l.text.is_empty() && matches!(l.kind.as_str(), "button" | "badge" | "panel" | "input" | "tooltip" | "dialogue") {
            let fstyle = l.font_path.as_deref().unwrap_or(l.font_style.as_str());
            let sc = l.font_scale.clamp(1, 6) as i32;
            let eff_px = if l.font_px > 0.5 {
                l.font_px.clamp(5.0, 240.0)
            } else if fstyle == "pixel" {
                (sc * 7) as f32
            } else {
                ttf_px_h(sc)
            };
            let max_line_w = l.text.split('\n').map(|ln| styled_text_width_px(ln, eff_px, fstyle)).max().unwrap_or(0);
            let vp_sc = (ch as f32 / 1080.0).clamp(0.30, 1.0);
            let pad = if l.icon.is_empty() {
                ((20.0 * vp_sc).round() as i32).clamp(4, 20)
            } else {
                ((52.0 * vp_sc).round() as i32).clamp(14, 52)
            };
            // Allow modest cross-OS fallback font-metric variance (e.g. DejaVuSans-Bold vs Arial/Segoe on Linux CI)
            let eff_w = (max_line_w as f32 * 0.90).round() as i32;
            if eff_w + pad > l.w {
                issues.push(json!({
                    "kind": "text_overflow", "id": l.id,
                    "text": l.text, "needed_w": max_line_w + pad, "actual_w": l.w
                }));
                if l.font_px > 0.5 {
                    let min_t = 5.0f32.min(eff_px);
                    let target_px = (eff_px * (l.w.saturating_sub(pad).max(16) as f32 / max_line_w.max(1) as f32)).floor().clamp(min_t, eff_px);
                    fix_hints.push(format!("patch {} w={} # or font_px={:.0}", l.id, max_line_w + pad + 8, target_px));
                } else {
                    let target_sc = (sc - 1).max(1);
                    fix_hints.push(format!("patch {} w={} # or scale={}", l.id, max_line_w + pad + 8, target_sc));
                }
            }
        }

        // 2b. Legibility & Roblox audit_ui.luau checks: [MICRO_TEXT] (<14px @ 1080p) and [FLAT_LABEL] (aspect >= 16:1)
        if !l.text.is_empty() && matches!(l.kind.as_str(), "text" | "label" | "button" | "badge" | "input" | "tooltip" | "dialogue") {
            let fstyle = l.font_path.as_deref().unwrap_or(l.font_style.as_str());
            let sc = l.font_scale.clamp(1, 6) as i32;
            let eff_px = if l.font_px > 0.5 {
                l.font_px.clamp(5.0, 240.0)
            } else if fstyle == "pixel" {
                (sc * 7) as f32
            } else {
                ttf_px_h(sc)
            };
            let scale_1080 = 1080.0 / (ch.max(1) as f32);
            let px_at_1080 = eff_px * scale_1080;
            let box_h_1080 = (l.h.max(1) as f32) * scale_1080;
            let eff_1080 = px_at_1080.min(box_h_1080 * 0.92);
            if eff_1080 < 14.0 {
                let min_h_canvas = ((14.0 / scale_1080) / 0.85).ceil() as i32;
                let min_px_canvas = (14.0 / scale_1080).ceil();
                issues.push(json!({
                    "kind": "micro_text", "id": l.id,
                    "detail": format!("[MICRO_TEXT] {:.1}px at 1080p (< 14px legible minimum)", eff_1080),
                    "px_1080": (eff_1080 * 10.0).round() / 10.0,
                    "min_px_1080": 14.0
                }));
                fix_hints.push(format!("patch {} h={} font_px={:.0}", l.id, l.h.max(min_h_canvas), min_px_canvas));
            }
            let aspect = l.w as f32 / l.h.max(1) as f32;
            let idl = l.id.to_lowercase();
            let is_divider = idl.contains("divider") || idl.contains("sep") || idl.contains("line");
            if !is_divider && aspect >= 16.0 {
                let target_h = ((l.w as f32) / 14.0).ceil() as i32;
                issues.push(json!({
                    "kind": "flat_label", "id": l.id,
                    "detail": format!("[FLAT_LABEL] aspect {:.1}:1 >= 16:1 (causes tiny TextScaled text in Studio)", aspect),
                    "aspect": (aspect * 10.0).round() / 10.0,
                    "max_aspect": 16.0
                }));
                fix_hints.push(format!("patch {} h={}", l.id, target_h.max(l.h + 8)));
            }
        }

        // 3. Real WCAG 2.1 contrast check (AA normal >= 4.5, AA large/bold >= 3.0) + worst-stop light gradient check (e.g. GRADS.Amber)
        if !l.text.is_empty() && matches!(l.kind.as_str(), "button" | "badge" | "panel" | "label" | "input" | "tooltip" | "dialogue") {
            let fg = if l.fg.is_empty() { [255, 255, 255] } else { hex_to_rgb(&l.fg) };
            // For labels with transparent/empty own bg, inherit enclosing parent panel gradient!
            let inherited_parent = if l.kind == "label" && l.bg_top.is_empty() {
                l.parent_id
                    .as_deref()
                    .and_then(|pid| spec.layers.iter().find(|p| p.id == pid && p.visible && !p.bg_top.is_empty()))
                    .or_else(|| {
                        spec.layers.iter().rev().find(|p| {
                            p.id != l.id && p.visible && p.kind == "panel" && !p.bg_top.is_empty() && contains_layer(p, l)
                        })
                    })
            } else {
                None
            };
            let has_own_or_parent_bg = l.kind != "label" || !l.bg_top.is_empty() || inherited_parent.is_some();
            if has_own_or_parent_bg {
                let (bg_t_hex, bg_b_hex) = if !l.bg_top.is_empty() {
                    (l.bg_top.as_str(), if l.bg_bot.is_empty() { l.bg_top.as_str() } else { l.bg_bot.as_str() })
                } else if let Some(par) = inherited_parent {
                    (par.bg_top.as_str(), if par.bg_bot.is_empty() { par.bg_top.as_str() } else { par.bg_bot.as_str() })
                } else {
                    (spec.theme.card_bg_top.as_str(), spec.theme.card_bg_bot.as_str())
                };
                let bg_t = hex_to_rgb(bg_t_hex);
                let bg_b = hex_to_rgb(bg_b_hex);
                let bg_mid = [
                    ((bg_t[0] as u16 + bg_b[0] as u16) / 2) as u8,
                    ((bg_t[1] as u16 + bg_b[1] as u16) / 2) as u8,
                    ((bg_t[2] as u16 + bg_b[2] as u16) / 2) as u8,
                ];
                let raw_ratio = contrast_ratio(fg, bg_mid);
                let worst_stop_ratio = contrast_ratio(fg, bg_t).min(contrast_ratio(fg, bg_b));
                let bright_lum = rel_luminance(bg_t).max(rel_luminance(bg_b));
                let has_explicit_dark_stroke = l.text_stroke >= 2.0
                    && rel_luminance(if !l.text_border.is_empty() { hex_to_rgb(&l.text_border) } else { [12, 8, 6] }) < 0.15;

                // Dedicated light-gradient contrast trap check (e.g. white text on GRADS.Amber #fde68a -> #f59e0b)
                if l.pattern != "rainbow"
                    && bright_lum > 0.42
                    && rel_luminance(fg) > 0.50
                    && worst_stop_ratio < 3.0
                    && !has_explicit_dark_stroke
                {
                    issues.push(json!({
                        "kind": "light_gradient_low_contrast",
                        "id": l.id,
                        "fg": if l.fg.is_empty() { "#ffffff" } else { l.fg.as_str() },
                        "bg_top": bg_t_hex,
                        "bg_bot": bg_b_hex,
                        "worst_stop_ratio": (worst_stop_ratio * 100.0).round() / 100.0,
                        "detail": format!(
                            "Light text on bright gradient ({} -> {}) on '{}' drops to {:.2}:1 contrast at lightest stop; use dark text (#1e120a) or dark text_stroke>=2.",
                            bg_t_hex, bg_b_hex, l.id, worst_stop_ratio
                        )
                    }));
                    fix_hints.push(format!("patch {} fg=#1e120a", l.id));
                } else if l.kind != "label" {
                    let outlined = matches!(l.kind.as_str(), "button" | "badge") || l.text_stroke >= 1.5;
                    let eff_ratio = if l.text_stroke >= 2.0 {
                        let out_rgb = if !l.text_border.is_empty() { hex_to_rgb(&l.text_border) } else { [12, 8, 6] };
                        raw_ratio.max(contrast_ratio(fg, out_rgb) * 0.72)
                    } else if outlined {
                        raw_ratio.max(contrast_ratio(fg, [bg_mid[0] / 2, bg_mid[1] / 2, bg_mid[2] / 2]) * 0.62)
                    } else {
                        raw_ratio
                    };
                    let is_large = if l.font_px > 0.5 { l.font_px >= 18.0 } else { (l.font_scale >= 2 && outlined) || l.font_scale >= 3 };
                    let min_wcag = if is_large { 3.0 } else { 4.5 };
                    if eff_ratio < min_wcag && l.pattern != "rainbow" {
                        let suggested = if rel_luminance(bg_mid) > 0.45 { "#1e120a" } else { "#ffffff" };
                        let fg_already_white = fg[0] >= 245 && fg[1] >= 245 && fg[2] >= 245;
                        issues.push(json!({
                            "kind": "low_contrast", "id": l.id,
                            "ratio": (raw_ratio * 100.0).round() / 100.0,
                            "required_wcag": min_wcag,
                            "wcag_level": if raw_ratio >= 3.0 { "AA_LARGE_ONLY" } else { "FAIL" }
                        }));
                        if fg_already_white && suggested == "#ffffff" {
                            fix_hints.push(format!("patch {} bg=#{:02x}{:02x}{:02x},#{:02x}{:02x}{:02x}", l.id, bg_t[0] * 3 / 4, bg_t[1] * 3 / 4, bg_t[2] * 3 / 4, bg_b[0] * 3 / 4, bg_b[1] * 3 / 4, bg_b[2] * 3 / 4));
                        } else {
                            fix_hints.push(format!("patch {} fg={}", l.id, suggested));
                        }
                    }
                }
            }
        }

        // 4. Mobile touch target check (and warning when missing UIAspectRatioConstraint)
        if is_mobile && matches!(l.kind.as_str(), "button" | "toggle" | "slot") && (l.w < 44 || l.h < 44) {
            let missing_ar = l.aspect_ratio <= 0.0;
            issues.push(json!({
                "kind": "small_touch_target",
                "id": l.id,
                "size": [l.w, l.h],
                "min": [44, 44],
                "missing_aspect_ratio_constraint": missing_ar,
                "detail": if missing_ar {
                    format!(
                        "Mobile touch target '{}' is {}x{}px (<44x44px) without UIAspectRatioConstraint (will squash/shrink further across mobile aspect ratios)",
                        l.id, l.w, l.h
                    )
                } else {
                    format!("Mobile touch target '{}' is {}x{}px (<44x44px minimum)", l.id, l.w, l.h)
                }
            }));
            fix_hints.push(format!("patch {} w={} h={}", l.id, l.w.max(48), l.h.max(48)));
        }

        // 5. Missing 3D preset or missing external PNG validation
        if matches!(l.kind.as_str(), "icon3d" | "slot") {
            if let Some(ref p) = l.preset {
                if !p.is_empty() && get_preset_dsl(p).is_none() {
                    issues.push(json!({ "kind": "unknown_preset", "id": l.id, "preset": p }));
                    fix_hints.push(format!("patch {} preset=sword", l.id));
                }
            }
        }
        if let Some(ref img_p) = l.image_path {
            if !img_p.is_empty() && !std::path::Path::new(img_p).is_file() {
                issues.push(json!({ "kind": "missing_image", "id": l.id, "image_path": img_p }));
                fix_hints.push(format!("patch {} img=<valid_png_path>", l.id));
            }
        }
    }

    // 6. Sibling overlap & container overflow check (catches panel/card/row collisions & bottom/right modal spill, ignores backdrop/fx/glow slabs & floating corner badges)
    let is_decor_panel = |l: &UiLayer| -> bool {
        l.kind == "panel"
            && (is_backdrop_layer(l, cwi, chi)
                || l.stroke_none
                || l.opacity < 0.35
                || (l.text.is_empty()
                    && (l.id.contains("_bg")
                        || l.id.contains("glow")
                        || l.id.contains("rim")
                        || l.id.contains("shadow")
                        || l.id.contains("decor")
                        || l.id.contains("frame"))))
    };
    let check_overlap = |k: &str| matches!(k, "panel" | "button" | "badge" | "bar" | "radial" | "slot" | "input" | "toggle" | "slider" | "skill_node");
    let is_tree_hidden = |mut idx_opt: Option<usize>| -> bool {
        for _ in 0..16 {
            let Some(k) = idx_opt else { break; };
            let cur = &spec.layers[k];
            if !cur.visible || cur.start_hidden { return true; }
            idx_opt = cur.parent_id.as_deref().and_then(|pid| spec.layers.iter().position(|p| p.id == pid));
        }
        false
    };
    for i in 0..spec.layers.len() {
        let a = &spec.layers[i];
        if !a.visible || is_tree_hidden(Some(i)) || !check_overlap(&a.kind) || is_decor_panel(a) { continue; }
        for j in (i + 1)..spec.layers.len() {
            let b = &spec.layers[j];
            if !b.visible || is_tree_hidden(Some(j)) || !check_overlap(&b.kind) || is_decor_panel(b) { continue; }
            let ix = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
            let iy = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
            if ix <= 4 || iy <= 4 { continue; }
            let area_a = (a.w * a.h).max(1) as f32;
            let area_b = (b.w * b.h).max(1) as f32;
            let inter = (ix * iy) as f32;
            let b_child_of_a = b.parent_id.as_deref() == Some(a.id.as_str());
            let a_child_of_b = a.parent_id.as_deref() == Some(b.id.as_str());
            let b_inset_in_a = b.x >= a.x + 2 && b.x + b.w <= a.x + a.w - 2 && b.y >= a.y + 2 && b.y + b.h <= a.y + a.h - 2;
            let a_inset_in_b = a.x >= b.x + 2 && a.x + a.w <= b.x + b.w - 2 && a.y >= b.y + 2 && a.y + a.h <= b.y + b.h - 2;
            let scroll_pair = a.id.contains("scroll_") && b.id.contains("scroll_");
            let a_encloses_b = (a.kind == "panel" && area_a > area_b * 1.18 && (inter / area_b) >= 0.88 && (b_inset_in_a || scroll_pair))
                || (b_child_of_a && (inter / area_b) >= 0.95);
            let b_encloses_a = (b.kind == "panel" && area_b > area_a * 1.18 && (inter / area_a) >= 0.88 && (a_inset_in_b || scroll_pair))
                || (a_child_of_b && (inter / area_a) >= 0.95);
            if a_encloses_b || b_encloses_a { continue; }
            if a.clip_children && b_child_of_a { continue; }
            if (a.opacity <= 0.001 && a.kind == "panel" && !b_child_of_a) || (b.opacity <= 0.001 && b.kind == "panel" && !a_child_of_b) { continue; }

            // Ignore intentional floating top-edge chrome (close buttons, slanted ribbons, floating tabs protruding above modal top)
            let is_top_chrome = b.skew_px != 0 || b.y < a.y || b.id.to_lowercase().contains("close") || b.id.to_lowercase().contains("ribbon");

            // Detect container overflow: child starts inside larger container panel `a` (earlier in z-order) and spills past bottom/right!
            if !is_top_chrome && a.kind == "panel" && area_a > area_b * 1.35 && b.x >= a.x && b.y >= a.y && b.x < a.x + a.w && b.y < a.y + a.h {
                let over_b = (b.y + b.h) - (a.y + a.h);
                let over_r = (b.x + b.w) - (a.x + a.w);
                let max_over = over_b.max(over_r);
                if max_over > 6 {
                    issues.push(json!({
                        "kind": "container_overflow", "container": a.id, "id": b.id,
                        "overflow_px": max_over,
                        "container_rect": [a.x, a.y, a.w, a.h],
                        "child_rect": [b.x, b.y, b.w, b.h]
                    }));
                    let fit_h = (a.y + a.h - b.y - 8).max(24).min(b.h);
                    fix_hints.push(format!("patch {} h={} # overflows container {} by {}px", b.id, fit_h, a.id, max_over));
                    continue;
                }
            }

            // Skip overlap against large outer window backdrop panels for floating chrome badges
            if is_top_chrome && a.kind == "panel" && area_a > area_b * 4.0 { continue; }

            let ratio = inter / area_a.min(area_b);
            if ratio > 0.18 {
                issues.push(json!({
                    "kind": "overlap", "a": a.id, "b": b.id,
                    "overlap_pct": (ratio * 100.0).round()
                }));
                fix_hints.push(format!("move {} 0,{}", b.id, iy + 8));
            }
        }
    }

    // 7. Roblox audit_ui.luau compatibility checks: Active=true blocking overlays, Scale-only, TextScaled+Constraint, Scroll AutomaticCanvasSize
    let mut blocking_overlays: Vec<String> = Vec::new();
    let clickable = |k: &str| matches!(k, "button" | "toggle" | "input" | "slider" | "skill_node");
    for (i, ov) in spec.layers.iter().enumerate() {
        if !ov.visible || clickable(&ov.kind) { continue; }
        if ov.active == Some(true) {
            let covers_btn = spec.layers.iter().enumerate().any(|(j, target)| {
                j < i && target.visible && clickable(&target.kind) && contains_layer(ov, target)
            });
            if covers_btn {
                blocking_overlays.push(ov.id.clone());
                issues.push(json!({
                    "kind": "blocking_active_overlay", "id": ov.id,
                    "detail": "Non-interactive layer with Active=true overlaps clickable control behind it"
                }));
                fix_hints.push(format!("patch {} active=false", ov.id));
            }
        }
    }
    // 7b. Automatic DisplayOrder conflict check across sibling ScreenGuis
    let my_order = spec.display_order();
    let peers = spec.peer_guis();
    let is_modal_mode = spec.layout_mode.to_ascii_lowercase().starts_with("modal");
    if let Some(ord) = my_order {
        if is_modal_mode && ord <= 0 {
            issues.push(json!({
                "kind": "display_order_conflict",
                "id": spec.title,
                "display_order": ord,
                "detail": format!("Modal ScreenGui '{}' has DisplayOrder={} (<= 0); may render behind HUD ScreenGuis", spec.title, ord)
            }));
            fix_hints.push("display_order 10".into());
        }
    }
    for (pname, pord) in &peers {
        let cur_ord = my_order.unwrap_or(0);
        if *pord == cur_ord {
            issues.push(json!({
                "kind": "display_order_conflict",
                "id": spec.title,
                "peer": pname,
                "display_order": cur_ord,
                "detail": format!("ScreenGui '{}' and peer '{}' share DisplayOrder={} (z-order race in PlayerGui)", spec.title, pname, cur_ord)
            }));
            fix_hints.push(format!("display_order {}", cur_ord + 10));
        } else if !is_modal_mode {
            let pl = pname.to_ascii_lowercase();
            let peer_is_modal = pl.contains("modal") || pl.contains("shop") || pl.contains("popup") || pl.contains("dialog");
            if peer_is_modal && *pord <= cur_ord {
                issues.push(json!({
                    "kind": "display_order_conflict",
                    "id": spec.title,
                    "peer": pname,
                    "display_order": cur_ord,
                    "peer_display_order": pord,
                    "detail": format!("HUD '{}' (DisplayOrder={}) renders above modal '{}' (DisplayOrder={})", spec.title, cur_ord, pname, pord)
                }));
                fix_hints.push(format!("display_order {}", (*pord - 5).max(0)));
            }
        }
    }

    // 7c. Automatic UICorner/UIStroke clipping check on ScrollingFrame / UIGridLayout without UIPadding
    for l in &spec.layers {
        if !l.visible { continue; }
        let is_scroll_or_grid = !l.scroll.is_empty() || l.layout_kind == "grid";
        if is_scroll_or_grid && l.layout_pad == 0 {
            let child_has_corner_or_stroke = spec.layers.iter().any(|c| {
                c.visible
                    && c.id != l.id
                    && (c.parent_id.as_deref() == Some(l.id.as_str()) || contains_layer(l, c))
                    && (c.radius_px > 0 || c.stroke_px > 0)
            });
            if l.radius_px > 0 || child_has_corner_or_stroke {
                let rec_pad = (l.radius_px / 2).max(8);
                issues.push(json!({
                    "kind": "scroll_corner_clip",
                    "id": l.id,
                    "layout_pad": 0,
                    "detail": format!(
                        "ScrollingFrame/UIGridLayout '{}' has ClipsDescendants=true with UIPadding=0; child UICorner/UIStroke borders clip against container edges",
                        l.id
                    )
                }));
                fix_hints.push(format!("patch {} pad={}", l.id, rec_pad));
            }
        }
    }

    let has_scroll_candidate = !spec.cards.is_empty()
        || spec.layers.iter().any(|l| {
            let idl = l.id.to_lowercase();
            !l.scroll.is_empty() || idl.contains("grid_tray") || idl.contains("scroll")
        });
    let wcag_ok = !issues.iter().any(|it| matches!(it.get("kind").and_then(|v| v.as_str()), Some("low_contrast" | "light_gradient_low_contrast")));
    let display_order_ok = !issues.iter().any(|it| it.get("kind").and_then(|v| v.as_str()) == Some("display_order_conflict"));
    let scroll_padding_ok = !issues.iter().any(|it| it.get("kind").and_then(|v| v.as_str()) == Some("scroll_corner_clip"));

    let offset_zero_ok = spec.layers.iter().filter(|l| l.visible).all(|l| l.w > 0 && l.h > 0);
    let anchor_center_ok = spec.layers.iter().filter(|l| l.visible).all(|l| l.x >= -(cw as i32) && l.y >= -(ch as i32));
    let scaled_stroke_ok = spec.layers.iter().filter(|l| l.visible).all(|l| l.stroke_px <= 16);
    let text_scaled_constrained_ok = !issues.iter().any(|it| it.get("kind").and_then(|v| v.as_str()) == Some("text_overflow"));
    let scroll_auto_canvas_y_ok = !has_scroll_candidate || spec.layers.iter().any(|l| l.visible && l.h >= 80);
    let micro_text_ok = !issues.iter().any(|it| it.get("kind").and_then(|v| v.as_str()) == Some("micro_text"));
    let flat_label_ok = !issues.iter().any(|it| it.get("kind").and_then(|v| v.as_str()) == Some("flat_label"));

    // 8. Anti-slop visual hierarchy warnings (spacing rhythm, consistent corner radii, Roblox TextButton UIGradient multiply & mobile touch target aspect constraint)
    let mut design_warnings: Vec<Value> = Vec::new();
    let mut textbutton_grad_warnings: Vec<Value> = Vec::new();
    let mut mobile_touch_warnings: Vec<Value> = Vec::new();
    let mut unsupported_glyph_warnings: Vec<Value> = Vec::new();
    let mut panel_radii: std::collections::HashSet<u32> = std::collections::HashSet::new();
    for l in &spec.layers {
        if !l.visible { continue; }
        if !l.text.is_empty() {
            let bad_glyphs = detect_unsupported_roblox_glyphs(&l.text);
            if !bad_glyphs.is_empty() {
                let chars_str: Vec<String> = bad_glyphs.iter().map(|c| c.to_string()).collect();
                let codes: Vec<String> = bad_glyphs.iter().map(|c| format!("U+{:04X}", *c as u32)).collect();
                let is_close = super::types::is_close_glyph_text(&l.text);
                let hint = if is_close {
                    format!("patch {} icon=close text=\"\" # auto-exports native 2-Frame vector X without tofu", l.id)
                } else {
                    format!("Replace unsupported Roblox glyph(s) [{}] in '{}' with ASCII, icon2d, or image asset", chars_str.join(", "), l.id)
                };
                let w = json!({
                    "kind": "unsupported_roblox_glyph",
                    "id": l.id,
                    "glyphs": chars_str,
                    "codepoints": codes,
                    "auto_vector_close": is_close && matches!(l.kind.as_str(), "button" | "badge"),
                    "detail": format!(
                        "Layer '{}' text contains glyph(s) [{}] ({}) unsupported in Roblox fonts (renders as tofu ▯). {}",
                        l.id,
                        bad_glyphs.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(", "),
                        codes.join(", "),
                        if is_close { "Use `icon=close` (roblox_ui_export auto-converts close buttons to native 2-Frame vector X)." } else { "Use ASCII text, native `icon2d`, or an uploaded image asset." }
                    ),
                    "fix_hint": hint.clone(),
                });
                unsupported_glyph_warnings.push(w.clone());
                design_warnings.push(w);
                fix_hints.push(hint);
            }
        }
        if l.kind == "panel" && l.radius_px > 0 && !is_backdrop_layer(l, cwi, chi) {
            panel_radii.insert(l.radius_px);
        }
        // Roblox trap detector (`textbutton_dark_gradient_multiply`): direct dark UIGradient on a TextButton multiplies TextColor3, making labels unreadable!
        if !l.text.is_empty()
            && matches!(l.kind.as_str(), "button" | "toggle" | "skill_node" | "cooldown_radial" | "viewport_card")
            && !l.bg_top.is_empty()
            && !l.bg_bot.is_empty()
            && !l.bg_top.eq_ignore_ascii_case(&l.bg_bot)
            && l.pattern != "rainbow"
        {
            let fg = if l.fg.is_empty() { [255, 255, 255] } else { hex_to_rgb(&l.fg) };
            let bg_t = hex_to_rgb(&l.bg_top);
            let bg_b = hex_to_rgb(&l.bg_bot);
            let dark_stop = if rel_luminance(bg_b) < rel_luminance(bg_t) { bg_b } else { bg_t };
            let bg_mid = [
                ((bg_t[0] as u16 + bg_b[0] as u16) / 2) as u8,
                ((bg_t[1] as u16 + bg_b[1] as u16) / 2) as u8,
                ((bg_t[2] as u16 + bg_b[2] as u16) / 2) as u8,
            ];
            let fg_mult = [
                ((fg[0] as u16 * dark_stop[0] as u16) / 255) as u8,
                ((fg[1] as u16 * dark_stop[1] as u16) / 255) as u8,
                ((fg[2] as u16 * dark_stop[2] as u16) / 255) as u8,
            ];
            let mult_ratio = contrast_ratio(fg_mult, bg_mid);
            if rel_luminance(dark_stop) < 0.35 && mult_ratio < 3.0 {
                let w = json!({
                    "kind": "textbutton_dark_gradient_multiply",
                    "id": l.id,
                    "bg_top": l.bg_top,
                    "bg_bot": l.bg_bot,
                    "direct_uigradients_multiplied_contrast": (mult_ratio * 100.0).round() / 100.0,
                    "export_safe": true,
                    "detail": format!(
                        "Dark UIGradient ({} -> {}) directly on Roblox TextButton '{}' multiplies TextColor3 (effective contrast {:.2}:1). MeshForge roblox_ui_export isolates BgFill + TextLabel automatically; in custom Luau use light tint UIGradient (255->208) over BackgroundColor3 or separate BgFrame + TextLabel.",
                        l.bg_top, l.bg_bot, l.id, mult_ratio
                    ),
                    "fix_hint": "Use roblox_ui_export (separates BgFill + Label) or light UIGradient 255->208 over BackgroundColor3"
                });
                textbutton_grad_warnings.push(w.clone());
                design_warnings.push(w);
            }
        }
        // Mobile small_touch_target without UIAspectRatioConstraint check (both mobile canvas and desktop->844x390 downscale)
        if matches!(l.kind.as_str(), "button" | "toggle" | "slot") && l.aspect_ratio <= 0.0 {
            let (mob_w, mob_h) = if is_mobile {
                (l.w as f32, l.h as f32)
            } else {
                (l.w as f32 * (844.0 / cw.max(1) as f32), l.h as f32 * (390.0 / ch.max(1) as f32))
            };
            if mob_w < 44.0 || mob_h < 44.0 {
                let ar = ((l.w as f32 / l.h.max(1) as f32) * 100.0).round() / 100.0;
                let w = json!({
                    "kind": "small_touch_target_no_aspect_ratio",
                    "id": l.id,
                    "canvas_size": [l.w, l.h],
                    "mobile_844x390_px": [mob_w.round() as i32, mob_h.round() as i32],
                    "min_mobile_px": [44, 44],
                    "missing_aspect_ratio_constraint": true,
                    "detail": format!(
                        "Control '{}' scales to {}x{}px on mobile 844x390 (<44x44px small_touch_target) and has no UIAspectRatioConstraint (aspect={:.2}); add UIAspectRatioConstraint or increase size for touch ergonomics.",
                        l.id, mob_w.round() as i32, mob_h.round() as i32, ar
                    ),
                    "fix_hint": format!("Add UIAspectRatioConstraint (aspect={:.2}) and/or enlarge '{}' so mobile size >= 44x44px", ar, l.id)
                });
                mobile_touch_warnings.push(w.clone());
                design_warnings.push(w);
            }
        }
        if !l.layout_kind.is_empty() && l.layout_gap < 4 {
            let child_cnt = spec.layers.iter().filter(|c| c.visible && c.parent_id.as_deref() == Some(l.id.as_str())).count();
            if child_cnt >= 3 {
                design_warnings.push(json!({
                    "kind": "cramped_container",
                    "id": l.id,
                    "detail": format!("Container '{}' has {} children with gap={}px (<4px)", l.id, child_cnt, l.layout_gap)
                }));
            }
        }
        // 9-Slice inset overflow check: warn when slice_left+slice_right >= widget_w or slice_top+slice_bottom >= widget_h
        if l.slice_center.is_some() && l.w > 0 && l.h > 0 {
            let (iw, ih) = l
                .image_path
                .as_deref()
                .and_then(super::img_decode::probe_image_dimensions)
                .map(|(w, h)| (w as i32, h as i32))
                .unwrap_or_else(|| {
                    if let Some([x0, y0, x1, y1]) = l.slice_center {
                        if !l.slice_insets && x1 > x0 && y1 > y0 {
                            (x0 + x1, y0 + y1)
                        } else {
                            (0, 0)
                        }
                    } else {
                        (0, 0)
                    }
                });
            if let Some([x0, y0, x1, y1]) = l.resolve_slice_center(iw, ih) {
                let right_src = if iw > 0 { (iw - x1).max(0) } else { x0 };
                let bot_src = if ih > 0 { (ih - y1).max(0) } else { y0 };
                let sc = l.resolve_slice_scale(iw, ih);
                let sl_l = (x0 as f32 * sc).round() as i32;
                let sl_r = (right_src as f32 * sc).round() as i32;
                let sl_t = (y0 as f32 * sc).round() as i32;
                let sl_b = (bot_src as f32 * sc).round() as i32;
                if sl_l + sl_r >= l.w || sl_t + sl_b >= l.h {
                    let hint = format!("patch {} slice_scale=auto", l.id);
                    let w = json!({
                        "kind": "nine_slice_overflow",
                        "id": l.id,
                        "slice_left": sl_l,
                        "slice_right": sl_r,
                        "slice_top": sl_t,
                        "slice_bottom": sl_b,
                        "widget_size": [l.w, l.h],
                        "slice_scale": sc,
                        "detail": format!(
                            "9-Slice '{}' inset overflow: slice_left+slice_right ({}+{}={}) vs widget_w={} or slice_top+slice_bottom ({}+{}={}) vs widget_h={} at SliceScale={:.3}",
                            l.id, sl_l, sl_r, sl_l + sl_r, l.w, sl_t, sl_b, sl_t + sl_b, l.h, sc
                        ),
                        "fix_hint": hint.clone(),
                    });
                    design_warnings.push(w.clone());
                    issues.push(w);
                    fix_hints.push(hint);
                }
            }
        }
    }
    if panel_radii.len() > 4 {
        design_warnings.push(json!({
            "kind": "inconsistent_radii",
            "count": panel_radii.len(),
            "detail": format!("{} distinct panel corner radii detected; standardize to 2-3 radius tokens", panel_radii.len())
        }));
    }

    json!({
        "ok": issues.is_empty(),
        "canvas": [cw, ch],
        "format": spec.format,
        "layout_mode": spec.layout_mode,
        "layer_count": spec.layers.len(),
        "card_count": spec.cards.len(),
        "issue_count": issues.len(),
        "design_warnings": design_warnings,
        "roblox_audit": {
            "offset_zero_ok": offset_zero_ok,
            "anchor_center_ok": anchor_center_ok,
            "scaled_stroke_ok": scaled_stroke_ok,
            "text_scaled_constrained_ok": text_scaled_constrained_ok,
            "wcag_contrast_ok": wcag_ok,
            "display_order_ok": display_order_ok,
            "scroll_padding_ok": scroll_padding_ok,
            "micro_text_ok": micro_text_ok,
            "flat_label_ok": flat_label_ok,
            "scroll_auto_canvas_y_ok": scroll_auto_canvas_y_ok,
            "has_scroll_frames": has_scroll_candidate,
            "screen_insets": if spec.layout_mode.eq_ignore_ascii_case("fullscreen") { "None" } else { "CoreUISafeInsets" },
            "text_button_gradient_safe": true,
            "text_button_gradient_warnings": textbutton_grad_warnings,
            "mobile_touch_warnings": mobile_touch_warnings,
            "roblox_glyphs_ok": unsupported_glyph_warnings.is_empty(),
            "unsupported_glyph_warnings": unsupported_glyph_warnings,
            "blocking_overlays": blocking_overlays
        },
        "issues": issues,
        "fix_hints": fix_hints,
    })
}

/// Audits `spec` against platform safe-area insets:
/// - `"roblox"`: 58px TopBar inset at top
/// - `"mobile"`: 44px top notch + 34px bottom home indicator
/// - `"tv"`: 5% overscan margin on all 4 sides
/// - `"all"`: checks all three platforms
pub fn audit_ui_safe_areas(spec: &UiGridSpec, platform: &str) -> Vec<UiAuditIssue> {
    let mut resolved = spec.clone();
    super::layout::resolve_retained_layouts(&mut resolved);
    let (cw_u, ch_u) = compute_ui_dimensions(&resolved);
    let (cw, ch) = (cw_u as i32, ch_u as i32);
    let checks = platform_safe_insets(platform, cw, ch);
    if checks.is_empty() {
        return Vec::new();
    }

    let mut out = Vec::new();
    for (plat_name, (il, it, ir, ib)) in checks {
        let sx0 = il.clamp(0, cw / 2);
        let sy0 = it.clamp(0, ch / 2);
        let sx1 = (cw - ir).max(sx0 + 16);
        let sy1 = (ch - ib).max(sy0 + 16);
        let sw = sx1 - sx0;
        let sh = sy1 - sy0;

        for l in &resolved.layers {
            if !l.visible || l.w <= 0 || l.h <= 0 || is_backdrop_layer(l, cw, ch) {
                continue;
            }
            if l.x < sx0 || l.y < sy0 || l.x + l.w > sx1 || l.y + l.h > sy1 {
                let nw = l.w.min(sw).max(16);
                let nh = l.h.min(sh).max(12);
                let nx = l.x.clamp(sx0, (sx1 - nw).max(sx0));
                let ny = l.y.clamp(sy0, (sy1 - nh).max(sy0));
                let mut edges = Vec::new();
                if l.y < sy0 { edges.push(format!("top by {}px", sy0 - l.y)); }
                if l.y + l.h > sy1 { edges.push(format!("bottom by {}px", l.y + l.h - sy1)); }
                if l.x < sx0 { edges.push(format!("left by {}px", sx0 - l.x)); }
                if l.x + l.w > sx1 { edges.push(format!("right by {}px", l.x + l.w - sx1)); }
                out.push(UiAuditIssue {
                    kind: "safe_area_intrusion".into(),
                    id: l.id.clone(),
                    platform: plat_name.into(),
                    detail: format!("Layer '{}' intrudes into {} safe area ({})", l.id, plat_name, edges.join(", ")),
                    rect: [l.x, l.y, l.w, l.h],
                    safe_rect: [sx0, sy0, sw, sh],
                    fix_hint: format!("patch {} rect={},{},{},{}", l.id, nx, ny, nw, nh),
                });
            }
        }
    }
    out
}

/// Deterministically auto-fixes off-canvas rects, safe-area intrusions, and font overflow in-place,
/// returning a concise list of applied fixes.
pub fn autofix_ui_spec(spec: &mut UiGridSpec, platform: &str) -> Vec<String> {
    super::layout::resolve_retained_layouts(spec);
    let (cw_u, ch_u) = compute_ui_dimensions(spec);
    let (cw, ch) = (cw_u as i32, ch_u as i32);
    let checks = platform_safe_insets(platform, cw, ch);

    let (mut sx0, mut sy0, mut sx1, mut sy1) = (0i32, 0i32, cw, ch);
    for (_, (il, it, ir, ib)) in &checks {
        sx0 = sx0.max(*il);
        sy0 = sy0.max(*it);
        sx1 = sx1.min(cw - *ir);
        sy1 = sy1.min(ch - *ib);
    }
    sx0 = sx0.clamp(0, cw / 2);
    sy0 = sy0.clamp(0, ch / 2);
    sx1 = sx1.max(sx0 + 16);
    sy1 = sy1.max(sy0 + 16);
    let sw = sx1 - sx0;
    let sh = sy1 - sy0;
    let has_safe = !checks.is_empty();

    let mut fixes: Vec<String> = Vec::new();

    // Pass 1: clamp off-canvas layers and shift safe-area intruders (skipping children of managed containers first so parents move cleanly)
    let managed_containers: std::collections::HashSet<String> = spec
        .layers
        .iter()
        .filter(|l| l.visible && !l.layout_kind.is_empty())
        .map(|l| l.id.clone())
        .collect();

    // Pass 1a: shift freeform backdrop panels that intrude into safe area together with all layers contained inside them (rigid group shift -> zero sibling overlap!)
    let mut panel_shifts: Vec<((i32, i32, i32, i32), (i32, i32), usize)> = Vec::new();
    for (idx, l) in spec.layers.iter_mut().enumerate() {
        if !l.visible || l.w <= 0 || l.h <= 0 || l.kind != "panel" || !l.layout_kind.is_empty() {
            continue;
        }
        let is_managed_child = l.parent_id.as_deref().map(|pid| managed_containers.contains(pid)).unwrap_or(false);
        let is_bg = l.id.starts_with("back_") || (l.x <= 2 && l.y <= 2 && l.w >= cw - 4 && l.h >= ch - 4);
        if is_managed_child || is_bg || !has_safe {
            continue;
        }
        if l.x < sx0 || l.y < sy0 || l.x + l.w > sx1 || l.y + l.h > sy1 {
            let orig = (l.x, l.y, l.w, l.h);
            let nw = l.w.min(sw).max(16);
            let nh = l.h.min(sh).max(12);
            let nx = l.x.clamp(sx0, (sx1 - nw).max(sx0));
            let ny = l.y.clamp(sy0, (sy1 - nh).max(sy0));
            let (dx, dy) = (nx - l.x, ny - l.y);
            if (dx, dy) != (0, 0) || nw != l.w || nh != l.h {
                l.x = nx; l.y = ny; l.w = nw; l.h = nh;
                fixes.push(format!("shifted '{}' group into {} safe area -> rect={},{},{},{}", l.id, platform, nx, ny, nw, nh));
                if (dx, dy) != (0, 0) {
                    panel_shifts.push((orig, (dx, dy), idx));
                }
            }
        }
    }
    if !panel_shifts.is_empty() {
        for (idx, l) in spec.layers.iter_mut().enumerate() {
            if !l.visible || l.w <= 0 || l.h <= 0 { continue; }
            if l.parent_id.as_deref().map(|pid| managed_containers.contains(pid)).unwrap_or(false) { continue; }
            for &(orig, (dx, dy), pidx) in &panel_shifts {
                if idx == pidx { continue; }
                let (ox, oy, ow, oh) = orig;
                let cx = l.x + l.w / 2;
                let cy = l.y + l.h / 2;
                if cx >= ox - 2 && cx <= ox + ow + 2 && cy >= oy - 2 && cy <= oy + oh + 2 && l.w <= ow + 4 && l.h <= oh + 4 {
                    l.x += dx;
                    l.y += dy;
                    break;
                }
            }
        }
    }

    for l in &mut spec.layers {
        if !l.visible || l.w <= 0 || l.h <= 0 {
            continue;
        }
        let is_managed_child = l
            .parent_id
            .as_deref()
            .map(|pid| managed_containers.contains(pid))
            .unwrap_or(false);
        if is_managed_child {
            continue;
        }
        // Off-canvas fix
        if l.x < 0 || l.y < 0 || l.x + l.w > cw || l.y + l.h > ch {
            let nw = l.w.min(cw).max(16);
            let nh = l.h.min(ch).max(12);
            let nx = l.x.clamp(0, (cw - nw).max(0));
            let ny = l.y.clamp(0, (ch - nh).max(0));
            if (l.x, l.y, l.w, l.h) != (nx, ny, nw, nh) {
                l.x = nx; l.y = ny; l.w = nw; l.h = nh;
                fixes.push(format!("clamped off-canvas '{}' -> rect={},{},{},{}", l.id, nx, ny, nw, nh));
            }
        }
        // Safe-area fix (includes containers whose bounds intrude!)
        let is_bg = l.id.starts_with("back_")
            || (l.kind == "panel" && l.layout_kind.is_empty() && l.x <= 2 && l.y <= 2 && l.w >= cw - 4 && l.h >= ch - 4);
        if has_safe && !is_bg && (l.x < sx0 || l.y < sy0 || l.x + l.w > sx1 || l.y + l.h > sy1) {
            let nw = l.w.min(sw).max(16);
            let nh = l.h.min(sh).max(12);
            let nx = l.x.clamp(sx0, (sx1 - nw).max(sx0));
            let ny = l.y.clamp(sy0, (sy1 - nh).max(sy0));
            if (l.x, l.y, l.w, l.h) != (nx, ny, nw, nh) {
                l.x = nx; l.y = ny; l.w = nw; l.h = nh;
                fixes.push(format!("shifted '{}' into {} safe area -> rect={},{},{},{}", l.id, platform, nx, ny, nw, nh));
            }
        }
    }

    // Reflow retained layouts so children follow shifted containers
    super::layout::resolve_retained_layouts(spec);

    // Pass 2: clamp any remaining child safe-area / off-canvas intrusions + fix text overflow via font_px
    for l in &mut spec.layers {
        if !l.visible || l.w <= 0 || l.h <= 0 {
            continue;
        }
        if !is_backdrop_layer(l, cw, ch) {
            let (bx0, by0, bx1, by1) = if has_safe { (sx0, sy0, sx1, sy1) } else { (0, 0, cw, ch) };
            if l.x < bx0 || l.y < by0 || l.x + l.w > bx1 || l.y + l.h > by1 {
                let nw = l.w.min(bx1 - bx0).max(16);
                let nh = l.h.min(by1 - by0).max(12);
                let nx = l.x.clamp(bx0, (bx1 - nw).max(bx0));
                let ny = l.y.clamp(by0, (by1 - nh).max(by0));
                if (l.x, l.y, l.w, l.h) != (nx, ny, nw, nh) {
                    l.x = nx; l.y = ny; l.w = nw; l.h = nh;
                    fixes.push(format!("clamped '{}' -> rect={},{},{},{}", l.id, nx, ny, nw, nh));
                }
            }
        }

        if !l.text.is_empty() && matches!(l.kind.as_str(), "button" | "badge" | "panel" | "input" | "tooltip" | "dialogue" | "text") {
            let fstyle = l.font_path.as_deref().unwrap_or(l.font_style.as_str());
            let sc = l.font_scale.clamp(1, 6) as i32;
            let eff_px = if l.font_px > 0.5 {
                l.font_px.clamp(5.0, 240.0)
            } else if fstyle == "pixel" {
                (sc * 7) as f32
            } else {
                ttf_px_h(sc)
            };
            let max_line_w = l.text.split('\n').map(|ln| styled_text_width_px(ln, eff_px, fstyle)).max().unwrap_or(0);
            let pad = if l.kind == "text" { 4 } else if l.icon.is_empty() { 20 } else { 52 };
            let avail = (l.w - pad).max(16);
            if max_line_w > avail {
                let min_t = 10.0f32.min(eff_px);
                let target_px = (eff_px * (avail as f32 / max_line_w.max(1) as f32)).floor().clamp(min_t, eff_px);
                if target_px < eff_px - 0.5 {
                    l.font_px = target_px;
                    fixes.push(format!("clamped font_px on '{}' ({:.0} -> {:.0})", l.id, eff_px, target_px));
                }
            }
            if l.kind == "text" {
                let idl = l.id.to_lowercase();
                let is_divider = idl.contains("divider") || idl.contains("sep") || idl.contains("line");
                let aspect = l.w as f32 / l.h.max(1) as f32;
                if !is_divider && aspect >= 16.0 {
                    let target_h = ((l.w as f32) / 14.0).ceil() as i32;
                    let nh = target_h.max(l.h + 4).min((ch - l.y).max(l.h));
                    if nh > l.h {
                        l.h = nh;
                        fixes.push(format!("expanded flat_label '{}' height -> h={}", l.id, nh));
                    }
                }
            }
        }

        // Pass 3: Automatic WCAG AA contrast repair (handles any user `--var` accent/theme color)
        if !l.text.is_empty()
            && matches!(l.kind.as_str(), "button" | "badge" | "panel" | "input" | "tooltip" | "dialogue")
            && l.pattern != "rainbow"
        {
            let fg = if l.fg.is_empty() { [255, 255, 255] } else { hex_to_rgb(&l.fg) };
            let bg_t = if l.bg_top.is_empty() { hex_to_rgb(&spec.theme.card_bg_top) } else { hex_to_rgb(&l.bg_top) };
            let bg_b = if l.bg_bot.is_empty() { bg_t } else { hex_to_rgb(&l.bg_bot) };
            let bg_mid = [
                ((bg_t[0] as u16 + bg_b[0] as u16) / 2) as u8,
                ((bg_t[1] as u16 + bg_b[1] as u16) / 2) as u8,
                ((bg_t[2] as u16 + bg_b[2] as u16) / 2) as u8,
            ];
            let outlined = matches!(l.kind.as_str(), "button" | "badge");
            let eff = |c_fg: [u8; 3], c_bg: [u8; 3]| -> f32 {
                let raw = contrast_ratio(c_fg, c_bg);
                if outlined {
                    raw.max(contrast_ratio(c_fg, [c_bg[0] / 2, c_bg[1] / 2, c_bg[2] / 2]) * 0.62)
                } else {
                    raw
                }
            };
            let is_large = if l.font_px > 0.5 { l.font_px >= 18.0 } else { (l.font_scale >= 2 && outlined) || l.font_scale >= 3 };
            let min_wcag = if is_large { 3.0 } else { 4.5 };
            if eff(fg, bg_mid) < min_wcag {
                let c_white = eff([255, 255, 255], bg_mid);
                let c_dark = eff([10, 14, 23], bg_mid);
                if c_white >= min_wcag && c_white >= c_dark {
                    l.fg = "#ffffff".into();
                    fixes.push(format!("autofixed WCAG contrast on '{}' -> fg=#ffffff", l.id));
                } else if c_dark >= min_wcag {
                    l.fg = "#0a0e17".into();
                    fixes.push(format!("autofixed WCAG contrast on '{}' -> fg=#0a0e17", l.id));
                } else {
                    // Mid-luminance background: darken bg slightly and use pure white text for guaranteed AA
                    let nt = format!("#{:02x}{:02x}{:02x}", (bg_t[0] as u16 * 55 / 100) as u8, (bg_t[1] as u16 * 55 / 100) as u8, (bg_t[2] as u16 * 55 / 100) as u8);
                    let nb = format!("#{:02x}{:02x}{:02x}", (bg_b[0] as u16 * 55 / 100) as u8, (bg_b[1] as u16 * 55 / 100) as u8, (bg_b[2] as u16 * 55 / 100) as u8);
                    l.bg_top = nt.clone();
                    l.bg_bot = nb.clone();
                    l.fg = "#ffffff".into();
                    fixes.push(format!("autofixed WCAG contrast on '{}' -> bg={},{} fg=#ffffff", l.id, nt, nb));
                }
            }
            // Roblox TextButton dark-gradient guard: ensure crisp light label + outline when bg_bot is dark
            if matches!(l.kind.as_str(), "button" | "toggle" | "skill_node" | "cooldown_radial" | "viewport_card")
                && !l.bg_top.is_empty()
                && !l.bg_bot.is_empty()
                && !l.bg_top.eq_ignore_ascii_case(&l.bg_bot)
            {
                let dark_stop = if rel_luminance(bg_b) < rel_luminance(bg_t) { bg_b } else { bg_t };
                let fg_now = if l.fg.is_empty() { [255, 255, 255] } else { hex_to_rgb(&l.fg) };
                let fg_mult = [
                    ((fg_now[0] as u16 * dark_stop[0] as u16) / 255) as u8,
                    ((fg_now[1] as u16 * dark_stop[1] as u16) / 255) as u8,
                    ((fg_now[2] as u16 * dark_stop[2] as u16) / 255) as u8,
                ];
                if rel_luminance(dark_stop) < 0.35 && contrast_ratio(fg_mult, bg_mid) < 3.0 {
                    if rel_luminance(fg_now) < 0.72 && rel_luminance(bg_mid) < 0.35 {
                        l.fg = "#ffffff".into();
                        fixes.push(format!(
                            "hardened TextButton '{}' dark-gradient text -> fg=#ffffff (roblox_ui_export isolates BgFill + Label)",
                            l.id
                        ));
                    }
                    if l.text_stroke < 1.5 {
                        l.text_stroke = 1.5;
                    }
                }
            }
        }
    }

    // Pass 2b: Harmonize font_px across sibling buttons in the same container so clamping one button
    // never leaves adjacent hotbar/dock buttons with mismatched typography sizes.
    let mut parent_min_btn_px: std::collections::HashMap<String, f32> = std::collections::HashMap::new();
    let mut parent_btn_clamped: std::collections::HashSet<String> = std::collections::HashSet::new();
    for l in &spec.layers {
        if !l.visible || l.kind != "button" || l.text.is_empty() {
            continue;
        }
        let Some(ref pid) = l.parent_id else { continue; };
        if l.font_px > 0.5 {
            parent_btn_clamped.insert(pid.clone());
            parent_min_btn_px
                .entry(pid.clone())
                .and_modify(|m| *m = m.min(l.font_px))
                .or_insert(l.font_px);
        }
    }
    for l in &mut spec.layers {
        if !l.visible || l.kind != "button" || l.text.is_empty() {
            continue;
        }
        let Some(ref pid) = l.parent_id else { continue; };
        if parent_btn_clamped.contains(pid) {
            if let Some(&min_px) = parent_min_btn_px.get(pid) {
                let cur_px = if l.font_px > 0.5 { l.font_px } else { ttf_px_h(l.font_scale.clamp(1, 6) as i32) };
                if cur_px > min_px + 0.5 {
                    l.font_px = min_px;
                    fixes.push(format!("harmonized sibling button font_px on '{}' ({:.0} -> {:.0})", l.id, cur_px, min_px));
                }
            }
        }
    }

    // Pass 2c: Add UIPadding to ScrollingFrame / UIGridLayout containers with zero padding to prevent UICorner/UIStroke clipping
    for i in 0..spec.layers.len() {
        let is_sg = spec.layers[i].visible
            && spec.layers[i].layout_pad == 0
            && (!spec.layers[i].scroll.is_empty() || spec.layers[i].layout_kind == "grid");
        if is_sg {
            let pad_px = (spec.layers[i].radius_px / 2).max(8);
            spec.layers[i].layout_pad = pad_px;
            fixes.push(format!("added UIPadding pad={}px on '{}' to prevent UICorner clipping", pad_px, spec.layers[i].id));
        }
    }

    fixes
}

/// Renders `spec` directly to RGBA (no PNG round-trip) and runs quantitative perceptual QA diff vs PNG/JPEG/WebP reference.
pub fn diff_ui_vs_ref(spec: &UiGridSpec, ref_img_path: &str) -> Result<Value, String> {
    let ref_bytes = std::fs::read(ref_img_path).map_err(|e| format!("Failed reading {}: {}", ref_img_path, e))?;
    let (rw, rh, ref_rgba) = decode_image_rgba(&ref_bytes).ok_or_else(|| "Reference file is not a valid PNG/JPEG/WebP".to_string())?;
    let (cw, ch, cur_rgba) = render_ui_grid_rgba(spec);
    let (rep, _) = meshforge_engine::render::qa_diff::compare_rgba_vs_ref(&cur_rgba, cw, ch, &ref_rgba, rw, rh, false);

    Ok(json!({
        "similarity_pct": rep.similarity_pct,
        "ssim": rep.ssim,
        "delta_e_mean": rep.delta_e_mean,
        "silhouette_iou": rep.silhouette_iou,
        "whiteout_pct": rep.whiteout_pct,
        "palette_delta_e": rep.palette_delta_e,
        "size_ratio": rep.size_ratio,
        "ref_size": rep.ref_size,
        "render_size": rep.render_size,
        "quadrants": {
            "TL": rep.quadrants[0],
            "TR": rep.quadrants[1],
            "BL": rep.quadrants[2],
            "BR": rep.quadrants[3]
        },
        "fix_hints": rep.fix_hints
    }))
}
