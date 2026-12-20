// Vector & Chamfer UI Shape Rasterizer (`path="M..."` & `cut=N`)
// Rasterizes clean transparent-alpha PNG silhouettes to `<out_dir>/shapes/<id>.png`
// so hexagons, beveled plaques, and angled brackets render 1:1 in Roblox Studio.

use std::path::Path;

use crate::textures::encode_png;

use super::draw::Canvas;
use super::draw_widgets::draw_freeform_layer;
use super::roblox_script::safe_ident;
use super::types::{UiGridSpec, UiLayer, UiTheme};

#[derive(Clone, Debug)]
pub struct RasterizedShape {
    pub id: String,
    #[allow(dead_code)]
    pub rel_path: String,
    pub abs_path: String,
    pub w: u32,
    pub h: u32,
    #[allow(dead_code)]
    pub png_bytes: Vec<u8>,
}

/// True when layer uses custom SVG vector path commands (`path` widget or `path="..."` attr).
#[inline]
pub(crate) fn layer_is_vector_path(l: &UiLayer) -> bool {
    l.kind == "path" || !l.path_data.is_empty()
}

/// True when layer should be rasterized to a transparent shape PNG for Roblox Studio parity:
/// always for vector `path="M..."`, and also for chamfered `cut=N` boxes when `rasterize_cut = true`.
#[inline]
pub(crate) fn layer_needs_shape_raster(l: &UiLayer, rasterize_cut: bool) -> bool {
    if !l.visible || l.w <= 0 || l.h <= 0 || l.opacity <= 0.001 {
        return false;
    }
    if layer_is_vector_path(l) {
        return true;
    }
    rasterize_cut
        && l.cut_px > 0
        && matches!(l.kind.as_str(), "panel" | "button" | "badge" | "slot")
}

/// Canonical relative filename (`shapes/<safe_id>.png`) for a rasterized shape layer.
pub(crate) fn shape_rel_path(l: &UiLayer, idx: usize) -> String {
    format!("shapes/{}.png", safe_ident(&l.id, idx))
}

/// Renders a clean, text-free, rotation-free transparent-alpha PNG silhouette for a `path` or `cut=N` layer.
pub fn rasterize_layer_shape_png(layer: &UiLayer, theme: &UiTheme) -> Option<(u32, u32, Vec<u8>)> {
    if !layer.visible || layer.w <= 0 || layer.h <= 0 || layer.opacity <= 0.001 {
        return None;
    }
    let mut shape = layer.clone();
    if shape.kind == "path" && shape.path_data.is_empty() && !shape.text.is_empty() {
        shape.path_data = shape.text.clone();
    }
    // Strip text, icon, rotation, animation, blur, and drop shadow so only the crisp vector/chamfer silhouette is baked.
    shape.text.clear();
    shape.sub_text.clear();
    shape.icon.clear();
    shape.rot_deg = 0.0;
    shape.anim.clear();
    shape.shadow = false;
    shape.blur_px = 0;

    let has_path = !shape.path_data.is_empty();
    let st_pad = if has_path && !shape.stroke_none && shape.stroke_px > 0 && !shape.border.is_empty() {
        shape.stroke_px as i32 + 2
    } else if has_path {
        1
    } else {
        0
    };
    let gl_pad = if !shape.glow.is_empty() {
        (if shape.glow_r > 0 { shape.glow_r } else { 14 }).min(32) as i32 + 2
    } else {
        0
    };
    let pad = st_pad.max(gl_pad);
    let cw = (shape.w + pad * 2).max(2) as usize;
    let ch = (shape.h + pad * 2).max(2) as usize;
    let mut canvas = Canvas::new_transparent(cw, ch);
    shape.x = pad;
    shape.y = pad;
    draw_freeform_layer(&mut canvas, &shape, None, theme, 0.0);
    let png = encode_png(cw as u32, ch as u32, &canvas.px);
    Some((cw as u32, ch as u32, png))
}

/// Rasterizes all eligible `path` (and `cut=N` when `rasterize_cut = true`) layers in `spec`
/// into `<out_dir>/shapes/<id>.png`, skipping layers that already carry an `rbxassetid://` asset_id.
pub fn export_spec_shapes_to_dir(
    spec: &UiGridSpec,
    out_dir: &Path,
    rasterize_cut: bool,
) -> Result<Vec<RasterizedShape>, String> {
    let mut resolved = spec.clone();
    super::layout::resolve_retained_layouts(&mut resolved);
    let shapes_dir = out_dir.join("shapes");
    let mut out = Vec::new();
    for (idx, l) in resolved.layers.iter().enumerate() {
        if !layer_needs_shape_raster(l, rasterize_cut) {
            continue;
        }
        if l.asset_id
            .as_deref()
            .map(|a| a.starts_with("rbxassetid://") || a.starts_with("rbxthumb://"))
            .unwrap_or(false)
        {
            continue;
        }
        let Some((w, h, png_bytes)) = rasterize_layer_shape_png(l, &resolved.theme) else {
            continue;
        };
        if out.is_empty() {
            std::fs::create_dir_all(&shapes_dir)
                .map_err(|e| format!("Failed creating '{}': {}", shapes_dir.display(), e))?;
        }
        let fname = format!("{}.png", safe_ident(&l.id, idx));
        let abs = shapes_dir.join(&fname);
        std::fs::write(&abs, &png_bytes)
            .map_err(|e| format!("Failed writing shape PNG '{}': {}", abs.display(), e))?;
        out.push(RasterizedShape {
            id: l.id.clone(),
            rel_path: format!("shapes/{}", fname),
            abs_path: abs.to_string_lossy().to_string(),
            w,
            h,
            png_bytes,
        });
    }
    Ok(out)
}
