// Retained Figma-Style Flexbox & Grid Layout Engine (`src/ui_maker/layout.rs`)
// Resolves parent -> child containers dynamically on every render & format resize (`apply_format`),
// supporting flex_row / hstack, flex_col / vstack, grid, justify, align_items, gap, padding, and aspect_ratio.

use std::collections::HashSet;
use super::types::UiGridSpec;

/// Resolves retained layout containers (`parent_id` + `layout_kind`) and `aspect_ratio` constraints in-place.
/// Runs up to 4 passes so nested Flex/Grid containers cascade cleanly without losing manual rects on free layers.
/// Applies `stretch` BEFORE `aspect_ratio` so aspect locks are never clobbered by container stretch.
pub fn resolve_retained_layouts(spec: &mut UiGridSpec) {
    if spec.layers.is_empty() {
        return;
    }

    let container_ids: HashSet<String> = spec
        .layers
        .iter()
        .filter(|l| l.visible && !l.layout_kind.is_empty())
        .map(|l| l.id.clone())
        .collect();

    // 1. Enforce explicit aspect-ratio locks on free (non-layout-managed) layers first
    for l in &mut spec.layers {
        let managed = l
            .parent_id
            .as_deref()
            .map(|pid| container_ids.contains(pid))
            .unwrap_or(false);
        if !managed && l.aspect_ratio > 0.01 && l.w > 0 {
            l.h = (l.w as f32 / l.aspect_ratio).round().max(8.0) as i32;
        }
    }

    // 2. Multi-pass parent -> children Flexbox/Grid resolution
    for _pass in 0..4 {
        let mut changed = false;
        let snapshot: Vec<(String, String, i32, i32, i32, i32, u32, u32, u32, String, String, i32)> = spec
            .layers
            .iter()
            .filter(|l| l.visible && !l.layout_kind.is_empty())
            .map(|l| {
                let top_extra = if !l.text.is_empty() {
                    let lh = if l.font_px > 0.5 {
                        (l.font_px * 0.72).round() as i32
                    } else {
                        l.font_scale as i32 * 9
                    };
                    (lh + 18).min(l.h / 3)
                } else {
                    0
                };
                (
                    l.id.clone(),
                    l.layout_kind.to_lowercase(),
                    l.x,
                    l.y,
                    l.w,
                    l.h,
                    l.layout_pad,
                    l.layout_gap,
                    l.layout_cols,
                    l.justify.to_lowercase(),
                    l.align_items.to_lowercase(),
                    top_extra,
                )
            })
            .collect();

        if snapshot.is_empty() {
            break;
        }

        for (pid, lkind, px, py, pw, ph, pad_u, gap_u, cols_u, justify, align_items, top_extra) in snapshot {
            let child_indices: Vec<usize> = spec
                .layers
                .iter()
                .enumerate()
                .filter(|(_, l)| l.visible && l.parent_id.as_deref() == Some(pid.as_str()))
                .map(|(i, _)| i)
                .collect();
            if child_indices.is_empty() {
                continue;
            }
            let pad = pad_u as i32;
            let gap = gap_u as i32;
            let inner_x = px + pad;
            let inner_y = py + pad + top_extra;
            let inner_w = (pw - pad * 2).max(16);
            let inner_h = (ph - pad * 2 - top_extra).max(16);
            let n = child_indices.len() as i32;

            match lkind.as_str() {
                "hstack" | "flex_row" | "row" => {
                    let total_gaps = gap * (n - 1).max(0);
                    let stretch_main = matches!(justify.as_str(), "stretch" | "fill");
                    let stretch_cross = align_items == "stretch";
                    let cw_each = ((inner_w - total_gaps) / n.max(1)).max(12);

                    // Resolve stretch FIRST, then enforce aspect_ratio so neither clobbers the other
                    for &ci in &child_indices {
                        let c = &mut spec.layers[ci];
                        let (mut nw, mut nh) = (c.w, c.h);
                        if stretch_main && stretch_cross {
                            if c.aspect_ratio > 0.01 {
                                let fit_h = (cw_each as f32 / c.aspect_ratio).round().max(8.0);
                                if fit_h <= inner_h as f32 {
                                    nw = cw_each;
                                    nh = fit_h as i32;
                                } else {
                                    nh = inner_h;
                                    nw = (inner_h as f32 * c.aspect_ratio).round().max(8.0) as i32;
                                }
                            } else {
                                nw = cw_each;
                                nh = inner_h;
                            }
                        } else if stretch_main {
                            nw = cw_each;
                            if c.aspect_ratio > 0.01 {
                                nh = (nw as f32 / c.aspect_ratio).round().max(8.0) as i32;
                            }
                        } else if stretch_cross {
                            nh = inner_h;
                            if c.aspect_ratio > 0.01 {
                                nw = (nh as f32 * c.aspect_ratio).round().max(8.0) as i32;
                            }
                        } else if c.aspect_ratio > 0.01 && nw > 0 {
                            nh = (nw as f32 / c.aspect_ratio).round().max(8.0) as i32;
                        }
                        if c.w != nw || c.h != nh {
                            c.w = nw;
                            c.h = nh;
                            changed = true;
                        }
                    }

                    let sum_w: i32 = child_indices.iter().map(|&ci| spec.layers[ci].w.max(1)).sum();
                    let total_used = sum_w + total_gaps;
                    let (mut cur_x, eff_gap) = match justify.as_str() {
                        "center" => (inner_x + ((inner_w - total_used) / 2).max(0), gap),
                        "end" | "right" => (inner_x + (inner_w - total_used).max(0), gap),
                        "between" | "space_between" if n > 1 => {
                            let sp = ((inner_w - sum_w) / (n - 1)).max(gap);
                            (inner_x, sp)
                        }
                        _ => (inner_x, gap),
                    };
                    for &ci in &child_indices {
                        let c = &mut spec.layers[ci];
                        let ny = match align_items.as_str() {
                            "center" => inner_y + (inner_h - c.h) / 2,
                            "end" | "bottom" => inner_y + inner_h - c.h,
                            "stretch" if c.aspect_ratio > 0.01 => inner_y + (inner_h - c.h) / 2,
                            _ => inner_y,
                        };
                        if c.x != cur_x || c.y != ny {
                            c.x = cur_x;
                            c.y = ny;
                            changed = true;
                        }
                        cur_x += c.w + eff_gap;
                    }
                }
                "vstack" | "flex_col" | "col" | "column" => {
                    let total_gaps = gap * (n - 1).max(0);
                    let stretch_main = matches!(justify.as_str(), "stretch" | "fill");
                    let stretch_cross = align_items == "stretch";
                    let ch_each = ((inner_h - total_gaps) / n.max(1)).max(12);

                    for &ci in &child_indices {
                        let c = &mut spec.layers[ci];
                        let (mut nw, mut nh) = (c.w, c.h);
                        if stretch_main && stretch_cross {
                            if c.aspect_ratio > 0.01 {
                                let fit_w = (ch_each as f32 * c.aspect_ratio).round().max(8.0);
                                if fit_w <= inner_w as f32 {
                                    nw = fit_w as i32;
                                    nh = ch_each;
                                } else {
                                    nw = inner_w;
                                    nh = (inner_w as f32 / c.aspect_ratio).round().max(8.0) as i32;
                                }
                            } else {
                                nw = inner_w;
                                nh = ch_each;
                            }
                        } else if stretch_main {
                            nh = ch_each;
                            if c.aspect_ratio > 0.01 {
                                nw = (nh as f32 * c.aspect_ratio).round().min(inner_w as f32).max(8.0) as i32;
                            }
                        } else if stretch_cross {
                            nw = inner_w;
                            if c.aspect_ratio > 0.01 {
                                nh = (nw as f32 / c.aspect_ratio).round().max(8.0) as i32;
                            }
                        } else if c.aspect_ratio > 0.01 && nw > 0 {
                            nh = (nw as f32 / c.aspect_ratio).round().max(8.0) as i32;
                        }
                        if c.w != nw || c.h != nh {
                            c.w = nw;
                            c.h = nh;
                            changed = true;
                        }
                    }

                    let sum_h: i32 = child_indices.iter().map(|&ci| spec.layers[ci].h.max(1)).sum();
                    let total_used = sum_h + total_gaps;
                    let (mut cur_y, eff_gap) = match justify.as_str() {
                        "center" => (inner_y + ((inner_h - total_used) / 2).max(0), gap),
                        "end" | "bottom" => (inner_y + (inner_h - total_used).max(0), gap),
                        "between" | "space_between" if n > 1 => {
                            let sp = ((inner_h - sum_h) / (n - 1)).max(gap);
                            (inner_y, sp)
                        }
                        _ => (inner_y, gap),
                    };
                    for &ci in &child_indices {
                        let c = &mut spec.layers[ci];
                        let nx = match align_items.as_str() {
                            "center" => inner_x + (inner_w - c.w) / 2,
                            "end" | "right" => inner_x + inner_w - c.w,
                            "stretch" if c.aspect_ratio > 0.01 => inner_x + (inner_w - c.w) / 2,
                            _ => inner_x,
                        };
                        if c.x != nx || c.y != cur_y {
                            c.x = nx;
                            c.y = cur_y;
                            changed = true;
                        }
                        cur_y += c.h + eff_gap;
                    }
                }
                "grid" => {
                    let cols = (cols_u.max(1) as i32).min(12);
                    let rows = ((n + cols - 1) / cols).max(1);
                    let cell_w = ((inner_w - gap * (cols - 1)) / cols).max(12);
                    let cell_h = ((inner_h - gap * (rows - 1)) / rows).max(12);
                    for (idx, &ci) in child_indices.iter().enumerate() {
                        let col = (idx as i32) % cols;
                        let row = (idx as i32) / cols;
                        let base_x = inner_x + col * (cell_w + gap);
                        let base_y = inner_y + row * (cell_h + gap);
                        let c = &mut spec.layers[ci];
                        let (nw, nh) = if c.aspect_ratio > 0.01 {
                            let fit_h = (cell_w as f32 / c.aspect_ratio).round().max(8.0);
                            if fit_h <= cell_h as f32 {
                                (cell_w, fit_h as i32)
                            } else {
                                ((cell_h as f32 * c.aspect_ratio).round().max(8.0) as i32, cell_h)
                            }
                        } else {
                            (cell_w, cell_h)
                        };
                        let nx = base_x + (cell_w - nw) / 2;
                        let ny = base_y + (cell_h - nh) / 2;
                        if c.x != nx || c.y != ny || c.w != nw || c.h != nh {
                            c.x = nx;
                            c.y = ny;
                            c.w = nw;
                            c.h = nh;
                            changed = true;
                        }
                    }
                }
                _ => {}
            }
        }
        if !changed {
            break;
        }
    }
}
