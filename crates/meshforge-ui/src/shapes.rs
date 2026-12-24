// Vector & Chamfer UI Shape Rasterizer (`path="M..."` & `cut=N`)
// Rasterizes clean transparent-alpha PNG silhouettes to `<out_dir>/shapes/<id>.png`
// so hexagons, beveled plaques, and angled brackets render 1:1 in Roblox Studio.

use std::path::Path;

use meshforge_engine::textures::encode_png;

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
    pub slice_center: Option<[i32; 4]>,
    pub slice_scale: f32,
    #[allow(dead_code)]
    pub png_bytes: Vec<u8>,
}

/// True when layer uses custom SVG vector path commands (`path` widget or `path="..."` attr).
#[inline]
pub(crate) fn layer_is_vector_path(l: &UiLayer) -> bool {
    l.kind == "path" || !l.path_data.is_empty()
}

/// True when layer should be rasterized to a transparent shape/9-slice PNG for Roblox Studio parity:
/// always for vector `path="M..."`, and when `rasterize_shapes = true` also for vector `icon2d`,
/// chamfered `cut=N`, Stud-Glass (`pat=studs|studs_stripes|...`), inner `rim=#hex`, or 2-stop `bg=#top,#bot` box widgets.
#[inline]
pub(crate) fn layer_needs_shape_raster(l: &UiLayer, rasterize_shapes: bool) -> bool {
    if !l.visible || l.w <= 0 || l.h <= 0 || l.opacity <= 0.001 {
        return false;
    }
    if layer_is_vector_path(l) || l.skew_px != 0 {
        return true;
    }
    if !rasterize_shapes {
        return false;
    }
    if l.kind == "icon2d" && !l.icon.is_empty() && !l.icon.eq_ignore_ascii_case("close") && !l.icon.eq_ignore_ascii_case("x") && l.image_path.is_none() && l.image_b64.is_none() {
        return true;
    }
    if !matches!(l.kind.as_str(), "panel" | "button" | "badge" | "slot") {
        return false;
    }
    if l.has_transparent_bg() || l.image_path.is_some() || l.image_b64.is_some() {
        return false;
    }
    let has_2stop = !l.bg_top.is_empty() && !l.bg_bot.is_empty() && !l.bg_top.eq_ignore_ascii_case(&l.bg_bot);
    l.cut_px > 0 || !l.pattern.is_empty() || !l.rim.is_empty() || has_2stop
}

/// Computes crisp 9-slice `(SliceCenter, SliceScale)` metadata for a rasterized Stud-Glass / 2-stop box shape.
pub(crate) fn compute_shape_slice(l: &UiLayer, png_w: u32, png_h: u32) -> Option<([i32; 4], f32)> {
    if layer_is_vector_path(l)
        || l.kind == "icon2d"
        || l.cut_px > 0
        || l.skew_px != 0
        || matches!(l.pattern.as_str(), "star_grid" | "stars" | "sunburst" | "rays" | "diamonds" | "sunburst_diamonds" | "sunburst_halftone" | "halftone" | "hex")
        || png_w < 20
        || png_h < 20
    {
        return None;
    }
    if let Some(sc) = l.resolve_slice_center(png_w as i32, png_h as i32) {
        let sscale = l.resolve_slice_scale(png_w as i32, png_h as i32);
        return Some((sc, sscale));
    }
    let iw = png_w as i32;
    let ih = png_h as i32;
    let border_px = if l.stroke_none { 0 } else { l.stroke_px.min(2) as i32 };
    let rim_px = if l.rim.is_empty() { 0 } else { 2 };
    let inset = ((l.radius_px as i32) + border_px + rim_px + 2)
        .clamp(6, (iw.min(ih) / 2 - 2).max(6));
    if inset * 2 + 2 >= iw || inset * 2 + 2 >= ih {
        return None;
    }
    let sl = [inset, inset, iw - inset, ih - inset];
    let mut tmp = l.clone();
    tmp.slice_center = Some(sl);
    tmp.slice_insets = false;
    let sscale = tmp.resolve_slice_scale(iw, ih);
    Some((sl, sscale))
}

/// Canonical relative filename (`shapes/<safe_id>.png`) for a rasterized shape layer.
pub(crate) fn shape_rel_path(l: &UiLayer, idx: usize) -> String {
    format!("shapes/{}.png", safe_ident(&l.id, idx))
}

/// Computes exact symmetric `(pad_x, pad_y)` padding added around `(l.w, l.h)` when rasterizing a shape layer.
/// Shared by both `rasterize_layer_shape_png` and `roblox_rbxmx.rs` so Scale bounds match 1:1 with zero squish.
pub(crate) fn shape_raster_padding(l: &UiLayer) -> (i32, i32) {
    if l.kind == "icon2d" && !l.icon.is_empty() {
        return (0, 0);
    }
    let has_path = !l.path_data.is_empty() || (l.kind == "path" && !l.text.is_empty());
    let st_pad = if has_path && !l.stroke_none && l.stroke_px > 0 && !l.border.is_empty() {
        l.stroke_px as i32 + 2
    } else if has_path {
        1
    } else {
        0
    };
    let gl_pad = if !l.glow.is_empty() {
        (if l.glow_r > 0 { l.glow_r } else { 14 }).min(44) as i32 + 2
    } else {
        0
    };
    let sk_pad = if l.skew_px != 0 { (l.skew_px.abs() + 1) / 2 + 2 } else { 0 };
    let pad_y = st_pad.max(gl_pad);
    let pad_x = pad_y.max(sk_pad);
    (pad_x, pad_y)
}

/// Renders a crisp 128x128 supersampled transparent-alpha PNG for an inline 2D vector icon (`l.icon`)
/// used inside `button`, `badge`, `slot`, `cooldown_radial`, or `skill_node`.
pub fn rasterize_inline_icon_png(layer: &UiLayer) -> Option<(u32, u32, Vec<u8>)> {
    if !layer.visible || layer.icon.is_empty()
        || layer.icon.eq_ignore_ascii_case("close")
        || layer.icon.eq_ignore_ascii_case("x")
    {
        return None;
    }
    let dim: usize = 128;
    let mut canvas = Canvas::new_transparent(dim, dim);
    let fg = if layer.fg.is_empty() {
        [255, 255, 255]
    } else {
        meshforge_engine::textures::hex_to_rgb(&layer.fg)
    };
    let outline = [10, 12, 18];
    super::icons2d::draw_vector_icon(&mut canvas, &layer.icon, (dim / 2) as i32, (dim / 2) as i32, 60, fg, outline);
    let png = encode_png(dim as u32, dim as u32, &canvas.px);
    Some((dim as u32, dim as u32, png))
}

/// Renders a crisp 2x supersampled anti-aliased `radial` gauge ring (text-free) so Roblox Studio
/// matches MeshForge's smooth circular gauge with zero jagged stair-stepping or arc seams.
pub fn rasterize_radial_ring_png(layer: &UiLayer, theme: &UiTheme) -> Option<(u32, u32, Vec<u8>)> {
    if !layer.visible || layer.kind != "radial" || layer.w <= 0 || layer.h <= 0 || layer.opacity <= 0.001 {
        return None;
    }
    let dim = (layer.w.max(layer.h) * 2).clamp(128, 320) as usize;
    let mut canvas = Canvas::new_transparent(dim, dim);
    let mut ring = layer.clone();
    ring.x = 0;
    ring.y = 0;
    ring.w = dim as i32;
    ring.h = dim as i32;
    ring.text.clear();
    ring.sub_text.clear();
    ring.rot_deg = 0.0;
    ring.anim.clear();
    ring.shadow = false;
    draw_freeform_layer(&mut canvas, &ring, None, theme, 0.0);
    let png = encode_png(dim as u32, dim as u32, &canvas.px);
    Some((dim as u32, dim as u32, png))
}

/// Renders a crisp 2x supersampled `cooldown_radial` tile (styled box + icon + exact 12-o'clock clockwise dark sweep, text-free)
/// so Roblox Studio matches MeshForge's cooldown sweep direction, opacity, border, and icon 1:1.
pub fn rasterize_cooldown_tile_png(layer: &UiLayer, theme: &UiTheme) -> Option<(u32, u32, Vec<u8>)> {
    if !layer.visible || layer.kind != "cooldown_radial" || layer.w <= 0 || layer.h <= 0 || layer.opacity <= 0.001 {
        return None;
    }
    let scale = 2i32;
    let cw = (layer.w * scale).clamp(128, 384) as usize;
    let ch = (layer.h * scale).clamp(128, 384) as usize;
    let mut canvas = Canvas::new_transparent(cw, ch);
    let mut tile = layer.clone();
    tile.x = 0;
    tile.y = 0;
    tile.w = cw as i32;
    tile.h = ch as i32;
    tile.radius_px = tile.radius_px.saturating_mul(scale as u32);
    tile.stroke_px = tile.stroke_px.saturating_mul(scale as u32);
    tile.text.clear();
    tile.sub_text.clear();
    tile.rot_deg = 0.0;
    tile.anim.clear();
    tile.shadow = false;
    // Draw exact tile chrome, icon, and clockwise sweep without numeric text overlay
    let prev_val = tile.value;
    tile.value = 0.0;
    draw_freeform_layer(&mut canvas, &tile, None, theme, 0.0);
    // Apply exact clockwise 12-o'clock sweep matching draw_widgets.rs (`[6, 10, 18]` @ 0.72) clipped to the tile's opaque alpha
    let frac = prev_val.clamp(0.0, 1.0);
    if frac > 0.005 {
        let cx = cw as f32 * 0.5;
        let cy = ch as f32 * 0.5;
        let rad_sq = ((cw.min(ch) as f32 * 0.5).max(4.0)).powi(2);
        let sweep = frac * std::f32::consts::TAU;
        for py in 0..ch {
            let dy = py as f32 + 0.5 - cy;
            for px in 0..cw {
                let idx = (py * cw + px) * 4;
                if canvas.px[idx + 3] < 8 { continue; }
                let dx = px as f32 + 0.5 - cx;
                if dx * dx + dy * dy <= rad_sq {
                    let mut ang = dx.atan2(-dy);
                    if ang < 0.0 { ang += std::f32::consts::TAU; }
                    if ang <= sweep {
                        canvas.blend(px as i32, py as i32, [6, 10, 18], 0.72);
                    }
                }
            }
        }
    }
    let png = encode_png(cw as u32, ch as u32, &canvas.px);
    Some((cw as u32, ch as u32, png))
}

/// Renders a clean, text-free, rotation-free transparent-alpha PNG silhouette for a `path`, `cut=N`,
/// or Stud-Glass 9-slice (`pat=studs|studs_stripes`, `rim=#hex`, 2-stop `bg=#top,#bot`) layer.
pub fn rasterize_layer_shape_png(layer: &UiLayer, theme: &UiTheme) -> Option<(u32, u32, Vec<u8>)> {
    if !layer.visible || layer.w <= 0 || layer.h <= 0 || layer.opacity <= 0.001 {
        return None;
    }
    let mut shape = layer.clone();
    if shape.kind == "path" && shape.path_data.is_empty() && !shape.text.is_empty() {
        shape.path_data = shape.text.clone();
    }
    // Supersample crisp vector `icon2d` sprites to at least 128px so they stay razor-sharp in Roblox Studio
    if shape.kind == "icon2d" && !shape.icon.is_empty() {
        let dim = shape.w.max(shape.h).max(128).min(256) as usize;
        let mut canvas = Canvas::new_transparent(dim, dim);
        shape.x = 0;
        shape.y = 0;
        shape.w = dim as i32;
        shape.h = dim as i32;
        shape.rot_deg = 0.0;
        shape.anim.clear();
        shape.shadow = false;
        draw_freeform_layer(&mut canvas, &shape, None, theme, 0.0);
        let png = encode_png(dim as u32, dim as u32, &canvas.px);
        return Some((dim as u32, dim as u32, png));
    }
    // Strip text, icon, rotation, animation, blur, and drop shadow so only the crisp vector/9-slice chrome is baked.
    shape.text.clear();
    shape.sub_text.clear();
    shape.icon.clear();
    shape.rot_deg = 0.0;
    shape.anim.clear();
    shape.shadow = false;
    shape.blur_px = 0;

    let has_path = !shape.path_data.is_empty();
    // Enforce crisp thin outer border (<= 2px) only for generic non-explicit 9-slice boxes (keep explicit/skewed/chamfered/vector strokes!)
    if !has_path && !shape.stroke_explicit && shape.cut_px == 0 && shape.skew_px == 0 && !shape.stroke_none && shape.stroke_px > 2 {
        shape.stroke_px = 2;
    }
    let (pad_x, pad_y) = shape_raster_padding(&shape);
    let cw = (shape.w + pad_x * 2).max(2) as usize;
    let ch = (shape.h + pad_y * 2).max(2) as usize;
    let mut canvas = Canvas::new_transparent(cw, ch);
    shape.x = pad_x;
    shape.y = pad_y;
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
        let (slice_center, slice_scale) = compute_shape_slice(l, w, h)
            .map(|(sc, ss)| (Some(sc), ss))
            .unwrap_or((None, 1.0));
        out.push(RasterizedShape {
            id: l.id.clone(),
            rel_path: format!("shapes/{}", fname),
            abs_path: abs.to_string_lossy().to_string(),
            w,
            h,
            slice_center,
            slice_scale,
            png_bytes,
        });
    }
    Ok(out)
}
