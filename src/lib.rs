// MeshForge Engine Library Crate
// Separating the 145k-line core engine (`lib`) from the thin CLI + MCP binary (`main.rs`)
// allows Cargo to cache the compiled engine rlib across MCP, Studio UI, CLI, and test edits.
#![recursion_limit = "256"]

pub mod anim;
pub mod curve;
pub mod export;
pub mod game_export;
pub mod lod;
pub mod math;
pub mod mesh;
pub mod particles;
pub mod pathtrace;
pub mod pool;
pub mod presets;
pub mod render;
pub mod rig;
pub mod roblox_cloud;
pub mod scene;
pub mod sdf;
pub mod sfx;
pub mod textures;
pub mod ui_maker;
pub mod vfx;
pub mod video;

pub mod fs_util {
    use std::fs;
    use std::path::Path;

    pub fn ensure_parent_dir(path: &str) {
        if let Some(par) = Path::new(path).parent().filter(|p| !p.as_os_str().is_empty()) {
            let _ = fs::create_dir_all(par);
        }
    }

    pub fn write_file_auto(path: &str, data: impl AsRef<[u8]>) -> std::io::Result<()> {
        ensure_parent_dir(path);
        fs::write(path, data)
    }
}
