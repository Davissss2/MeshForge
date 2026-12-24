// 1-Click Anime VFX Sprite & Flipbook Cleaner + Open Cloud Uploader (`prep_vfx`)
// Cleans Nano Banana / AI-generated VFX sprites (luma_alpha or corner chroma), feathers cell borders
// to alpha=0, validates 1x1 / 2x2 / 4x4 / 8x8 cells, optionally uploads to Roblox Open Cloud, and
// safely merges the resolved ImageId into Polaris `AssetIds.luau`.

use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::path::Path;

use crate::fs_util::write_file_auto;
use crate::roblox_cloud::{load_cloud_cfg, upload_file_to_roblox};
use crate::textures::encode_png;
use crate::textures::decode_image_rgba;
use crate::roblox_assets::merge_and_write_asset_ids_luau;

pub struct PrepVfxOptions {
    pub path: String,
    pub out_path: Option<String>,
    pub grid: String,      // "1x1" | "2x2" | "4x4" | "8x8"
    pub mode: String,      // "luma_alpha" | "chroma"
    pub feather: u32,      // border feather in px per cell (default 2)
    pub upload: bool,
    pub name: Option<String>,
    pub polaris_root: Option<String>,
    pub out_assets: Option<String>,
    pub api_key: Option<String>,
    pub env_path: Option<String>,
    pub creator_id: Option<String>,
    pub is_group: bool,
}

fn parse_grid(grid: &str) -> (u32, u32) {
    let low = grid.trim().to_lowercase();
    if let Some((a, b)) = low.split_once('x') {
        if let (Ok(c), Ok(r)) = (a.trim().parse::<u32>(), b.trim().parse::<u32>()) {
            if c >= 1 && r >= 1 && c <= 16 && r <= 16 {
                return (c, r);
            }
        }
    }
    (1, 1)
}

fn apply_luma_alpha(rgba: &mut [u8]) {
    for px in rgba.chunks_exact_mut(4) {
        let r = px[0] as f32;
        let g = px[1] as f32;
        let b = px[2] as f32;
        let a_in = px[3] as f32 / 255.0;
        let max_c = r.max(g).max(b);
        let luma = 0.299 * r + 0.587 * g + 0.114 * b;
        // Blend max-channel & perceptual luma so saturated neon crimson/blue keeps vivid punch
        let energy = max_c * 0.78 + luma * 0.22;
        if energy <= 10.0 {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
            px[3] = 0;
        } else {
            let t = ((energy - 10.0) / 42.0).clamp(0.0, 1.0);
            let alpha = (t * t * (3.0 - 2.0 * t)) * a_in;
            // Unpremultiply against black so edges glow cleanly without dark halos
            let inv = if alpha > 0.04 { (1.0 / alpha).min(2.8) } else { 1.0 };
            px[0] = (r * inv).min(255.0).round() as u8;
            px[1] = (g * inv).min(255.0).round() as u8;
            px[2] = (b * inv).min(255.0).round() as u8;
            px[3] = (alpha * 255.0).clamp(0.0, 255.0).round() as u8;
        }
    }
}

fn apply_chroma_cell(rgba: &mut [u8], w: usize, ox: usize, oy: usize, cw: usize, ch: usize) {
    if cw < 2 || ch < 2 { return; }
    let corners = [
        (ox, oy),
        (ox + cw - 1, oy),
        (ox, oy + ch - 1),
        (ox + cw - 1, oy + ch - 1),
    ];
    let mut bg = [0.0f32; 3];
    for &(cx, cy) in &corners {
        let idx = (cy * w + cx) * 4;
        bg[0] += rgba[idx] as f32;
        bg[1] += rgba[idx + 1] as f32;
        bg[2] += rgba[idx + 2] as f32;
    }
    bg[0] *= 0.25; bg[1] *= 0.25; bg[2] *= 0.25;

    let mut vis = vec![false; cw * ch];
    let mut q: VecDeque<(usize, usize)> = VecDeque::new();
    let dist_bg = |x: usize, y: usize, buf: &[u8]| -> f32 {
        let idx = ((oy + y) * w + (ox + x)) * 4;
        let dr = buf[idx] as f32 - bg[0];
        let dg = buf[idx + 1] as f32 - bg[1];
        let db = buf[idx + 2] as f32 - bg[2];
        (dr * dr + dg * dg + db * db).sqrt()
    };

    for x in 0..cw {
        for &y in &[0, ch - 1] {
            if dist_bg(x, y, rgba) <= 44.0 && !vis[y * cw + x] {
                vis[y * cw + x] = true;
                q.push_back((x, y));
            }
        }
    }
    for y in 0..ch {
        for &x in &[0, cw - 1] {
            if dist_bg(x, y, rgba) <= 44.0 && !vis[y * cw + x] {
                vis[y * cw + x] = true;
                q.push_back((x, y));
            }
        }
    }
    while let Some((x, y)) = q.pop_front() {
        let idx = ((oy + y) * w + (ox + x)) * 4;
        rgba[idx + 3] = 0;
        let nbrs = [
            (x.wrapping_sub(1), y),
            (x + 1, y),
            (x, y.wrapping_sub(1)),
            (x, y + 1),
        ];
        for (nx, ny) in nbrs {
            if nx < cw && ny < ch && !vis[ny * cw + nx] {
                let d = dist_bg(nx, ny, rgba);
                if d <= 42.0 {
                    vis[ny * cw + nx] = true;
                    q.push_back((nx, ny));
                } else if d <= 68.0 {
                    let nidx = ((oy + ny) * w + (ox + nx)) * 4;
                    let t = ((d - 42.0) / 26.0).clamp(0.0, 1.0);
                    rgba[nidx + 3] = ((rgba[nidx + 3] as f32) * t).round() as u8;
                }
            }
        }
    }
}

fn feather_cell_borders(rgba: &mut [u8], w: usize, ox: usize, oy: usize, cw: usize, ch: usize, feather: usize) {
    if feather == 0 { return; }
    for y in 0..ch {
        let dy = y.min(ch - 1 - y);
        for x in 0..cw {
            let dx = x.min(cw - 1 - x);
            let d = dx.min(dy);
            if d < feather {
                let idx = ((oy + y) * w + (ox + x)) * 4;
                if d == 0 {
                    rgba[idx + 3] = 0;
                } else {
                    let f = d as f32 / feather as f32;
                    rgba[idx + 3] = ((rgba[idx + 3] as f32) * f).round() as u8;
                }
            }
        }
    }
}

pub fn run_prep_vfx(opts: &PrepVfxOptions) -> Result<Value, String> {
    let raw = std::fs::read(&opts.path)
        .map_err(|e| format!("prep_vfx cannot read '{}': {}", opts.path, e))?;
    let (w, h, mut rgba) = decode_image_rgba(&raw)
        .ok_or_else(|| format!("prep_vfx cannot decode image '{}'", opts.path))?;
    let (cols, rows) = parse_grid(&opts.grid);
    let wu = w as usize;
    let cw = (w / cols).max(1) as usize;
    let ch = (h / rows).max(1) as usize;
    let feather = opts.feather.min(24) as usize;
    let mode_l = opts.mode.to_lowercase();

    if mode_l == "chroma" {
        for ry in 0..rows as usize {
            for cx in 0..cols as usize {
                apply_chroma_cell(&mut rgba, wu, cx * cw, ry * ch, cw, ch);
            }
        }
    } else {
        apply_luma_alpha(&mut rgba);
    }

    for ry in 0..rows as usize {
        for cx in 0..cols as usize {
            feather_cell_borders(&mut rgba, wu, cx * cw, ry * ch, cw, ch, feather);
        }
    }

    // Validate cleaned cells
    let mut active_frames = 0u32;
    let mut empty_frames: Vec<u32> = Vec::new();
    let mut dirty_border_frames: Vec<u32> = Vec::new();
    for ry in 0..rows {
        for cx in 0..cols {
            let fi = ry * cols + cx;
            let ox = cx as usize * cw;
            let oy = ry as usize * ch;
            let mut max_a = 0u8;
            let mut border_a = 0u8;
            for y in 0..ch {
                for x in 0..cw {
                    let a = rgba[((oy + y) * wu + (ox + x)) * 4 + 3];
                    if a > max_a { max_a = a; }
                    if x == 0 || y == 0 || x + 1 == cw || y + 1 == ch {
                        if a > border_a { border_a = a; }
                    }
                }
            }
            if max_a < 8 { empty_frames.push(fi); } else { active_frames += 1; }
            if border_a > 24 { dirty_border_frames.push(fi); }
        }
    }

    let src_p = Path::new(&opts.path);
    let stem = src_p.file_stem().and_then(|s| s.to_str()).unwrap_or("vfx_sprite");
    let out_path = opts.out_path.clone().unwrap_or_else(|| {
        src_p.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(|p| p.join(format!("{}_clean.png", stem)).to_string_lossy().to_string())
            .unwrap_or_else(|| format!("{}_clean.png", stem))
    });
    let png = encode_png(w, h, &rgba);
    write_file_auto(&out_path, &png).map_err(|e| format!("prep_vfx write error: {}", e))?;

    let mut decal_id: Option<String> = None;
    let mut image_id: Option<String> = None;
    let mut upload_err: Option<String> = None;
    let mut asset_ids_file: Option<String> = None;

    if opts.upload {
        let asset_name = opts.name.as_deref().filter(|s| !s.trim().is_empty()).unwrap_or(stem);
        let cloud_args = json!({
            "api_key": opts.api_key,
            "creator_id": opts.creator_id,
            "is_group": opts.is_group,
            "env_path": opts.env_path,
            "polaris_root": opts.polaris_root,
        });
        match load_cloud_cfg(&cloud_args).and_then(|cfg| {
            upload_file_to_roblox(&cfg, Path::new(&out_path), Some(asset_name))
        }) {
            Ok(up) => {
                let eff_id = up.image_id.as_deref()
                    .map(|id| format!("rbxassetid://{}", id))
                    .unwrap_or_else(|| up.rbx_url.clone());
                decal_id = Some(up.rbx_url.clone());
                image_id = Some(eff_id.clone());
                let assets_target = opts.out_assets.clone().or_else(|| {
                    opts.polaris_root.as_deref().map(|pr| {
                        Path::new(pr).join("src/Shared/AssetIds.luau").to_string_lossy().to_string()
                    })
                });
                if let Some(ap) = assets_target {
                    let mut map = HashMap::new();
                    map.insert(asset_name.to_string(), eff_id);
                    if merge_and_write_asset_ids_luau(Path::new(&ap), &map).is_ok() {
                        asset_ids_file = Some(ap);
                    }
                }
            }
            Err(e) => upload_err = Some(e),
        }
    }

    Ok(json!({
        "ok": empty_frames.is_empty() && dirty_border_frames.is_empty() && upload_err.is_none(),
        "out_path": out_path,
        "width": w,
        "height": h,
        "bytes": png.len(),
        "grid": format!("{}x{}", cols, rows),
        "mode": mode_l,
        "feather": feather,
        "active_frames": active_frames,
        "total_frames": cols * rows,
        "empty_frames": empty_frames,
        "dirty_alpha_border_frames": dirty_border_frames,
        "clean": empty_frames.is_empty() && dirty_border_frames.is_empty(),
        "decal_id": decal_id,
        "image_id": image_id,
        "asset_ids_file": asset_ids_file,
        "upload_error": upload_err,
    }))
}
