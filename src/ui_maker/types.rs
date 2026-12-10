// MeshForge Figma-Style UI Maker Data Structures & Theme Presets

use serde::{Deserialize, Serialize};

fn default_shadow() -> f32 { 0.42 }
fn default_cut() -> u32 { 28 }
fn default_true() -> bool { true }
fn default_scale() -> f32 { 1.0 }
fn default_font_scale() -> u32 { 3 }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UiTheme {
    pub name: String,
    pub outer_bg: String,
    pub outer_border: String,
    pub outer_border_hi: String,
    pub card_bg_top: String,
    pub card_bg_bot: String,
    pub card_border: String,
    pub card_corner_accent: String,
    pub badge_fg: String,
    pub badge_outline: String,
    #[serde(default = "default_shadow")]
    pub shadow_alpha: f32,
    #[serde(default = "default_cut")]
    pub corner_cut_px: u32,
    #[serde(default = "default_true")]
    pub show_glow: bool,
}

impl UiTheme {
    pub fn pixel_armory() -> Self {
        Self {
            name: "pixel_armory".into(),
            outer_bg: "#07101c".into(),
            outer_border: "#c28612".into(),
            outer_border_hi: "#ffd43b".into(),
            card_bg_top: "#167ad0".into(),
            card_bg_bot: "#084b96".into(),
            card_border: "#4cc0ff".into(),
            card_corner_accent: "#55c8ff".into(),
            badge_fg: "#ffffff".into(),
            badge_outline: "#080b12".into(),
            shadow_alpha: 0.42,
            corner_cut_px: 28,
            show_glow: true,
        }
    }

    pub fn rpg_bronze() -> Self {
        Self {
            name: "rpg_bronze".into(),
            outer_bg: "#120d0a".into(),
            outer_border: "#8c5c26".into(),
            outer_border_hi: "#e8b45a".into(),
            card_bg_top: "#33261d".into(),
            card_bg_bot: "#1a130e".into(),
            card_border: "#b5813d".into(),
            card_corner_accent: "#d99f4a".into(),
            badge_fg: "#fff5d6".into(),
            badge_outline: "#0d0805".into(),
            shadow_alpha: 0.50,
            corner_cut_px: 18,
            show_glow: true,
        }
    }

    pub fn cyber_hud() -> Self {
        Self {
            name: "cyber_hud".into(),
            outer_bg: "#060b14".into(),
            outer_border: "#0e7490".into(),
            outer_border_hi: "#22d3ee".into(),
            card_bg_top: "#10253a".into(),
            card_bg_bot: "#091321".into(),
            card_border: "#22d3ee".into(),
            card_corner_accent: "#38bdf8".into(),
            badge_fg: "#e0f7ff".into(),
            badge_outline: "#04080f".into(),
            shadow_alpha: 0.48,
            corner_cut_px: 20,
            show_glow: true,
        }
    }

    pub fn tactical_dark() -> Self {
        Self {
            name: "tactical_dark".into(),
            outer_bg: "#0d0f12".into(),
            outer_border: "#9a5b13".into(),
            outer_border_hi: "#f59e0b".into(),
            card_bg_top: "#262b33".into(),
            card_bg_bot: "#171a20".into(),
            card_border: "#525b68".into(),
            card_corner_accent: "#f59e0b".into(),
            badge_fg: "#fef3c7".into(),
            badge_outline: "#0a0b0e".into(),
            shadow_alpha: 0.48,
            corner_cut_px: 16,
            show_glow: false,
        }
    }

    pub fn pastel_arcade() -> Self {
        Self {
            name: "pastel_arcade".into(),
            outer_bg: "#102448".into(),
            outer_border: "#e05a2b".into(),
            outer_border_hi: "#ff884d".into(),
            card_bg_top: "#29a8f2".into(),
            card_bg_bot: "#1468c8".into(),
            card_border: "#fff4b8".into(),
            card_corner_accent: "#ffd84d".into(),
            badge_fg: "#ffffff".into(),
            badge_outline: "#121830".into(),
            shadow_alpha: 0.36,
            corner_cut_px: 24,
            show_glow: true,
        }
    }

    pub fn clean_pro() -> Self {
        Self {
            name: "clean_pro".into(),
            outer_bg: "#111318".into(),
            outer_border: "#2a303c".into(),
            outer_border_hi: "#3d4656".into(),
            card_bg_top: "#1c2029".into(),
            card_bg_bot: "#151820".into(),
            card_border: "#323a48".into(),
            card_corner_accent: "#4f8ef7".into(),
            badge_fg: "#e8edf5".into(),
            badge_outline: "#0b0d12".into(),
            shadow_alpha: 0.32,
            corner_cut_px: 12,
            show_glow: false,
        }
    }

    pub fn roblox_sim() -> Self {
        Self {
            name: "roblox_sim".into(),
            outer_bg: "#633619".into(),
            outer_border: "#3b1e0c".into(),
            outer_border_hi: "#140b06".into(),
            card_bg_top: "#c4ff2a".into(),
            card_bg_bot: "#4bc600".into(),
            card_border: "#140b06".into(),
            card_corner_accent: "#ffcb2b".into(),
            badge_fg: "#ffffff".into(),
            badge_outline: "#100804".into(),
            shadow_alpha: 0.44,
            corner_cut_px: 0,
            show_glow: false,
        }
    }

    pub fn anime_emerald() -> Self {
        Self {
            name: "anime_emerald".into(),
            outer_bg: "#071f07".into(),
            outer_border: "#0e4d0e".into(),
            outer_border_hi: "#44f224".into(),
            card_bg_top: "#d4f536".into(),
            card_bg_bot: "#24a818".into(),
            card_border: "#58f52c".into(),
            card_corner_accent: "#f0ff2e".into(),
            badge_fg: "#ffffff".into(),
            badge_outline: "#071606".into(),
            shadow_alpha: 0.46,
            corner_cut_px: 0,
            show_glow: true,
        }
    }

    pub fn by_name(name: &str) -> Option<Self> {
        match name.to_lowercase().as_str() {
            "pixel_armory" | "armory" => Some(Self::pixel_armory()),
            "rpg_bronze" | "rpg" => Some(Self::rpg_bronze()),
            "cyber_hud" | "cyber" => Some(Self::cyber_hud()),
            "tactical_dark" | "tactical" => Some(Self::tactical_dark()),
            "pastel_arcade" | "arcade" => Some(Self::pastel_arcade()),
            "clean_pro" | "minimal" => Some(Self::clean_pro()),
            "roblox_sim" | "roblox" | "sim" => Some(Self::roblox_sim()),
            "anime_emerald" | "anime" | "emerald" => Some(Self::anime_emerald()),
            _ => None,
        }
    }
}

pub fn list_ui_themes() -> Vec<UiTheme> {
    vec![
        UiTheme::pixel_armory(),
        UiTheme::rpg_bronze(),
        UiTheme::cyber_hud(),
        UiTheme::tactical_dark(),
        UiTheme::pastel_arcade(),
        UiTheme::clean_pro(),
        UiTheme::roblox_sim(),
        UiTheme::anime_emerald(),
    ]
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UiCardSpec {
    pub badge: String,
    pub title: String,
    #[serde(default)]
    pub preset: Option<String>,
    #[serde(default)]
    pub dsl: Option<String>,
    #[serde(default)]
    pub rarity: Option<String>,
    #[serde(default = "default_scale")]
    pub scale: f32,
    #[serde(default)]
    pub offset_x: f32,
    #[serde(default)]
    pub offset_y: f32,
    #[serde(default)]
    pub sub_badge: Option<String>,
    #[serde(default)]
    pub yaw: f32,
    #[serde(default)]
    pub pitch: f32,
}

impl UiCardSpec {
    pub fn preset_card(badge: &str, title: &str, preset: &str) -> Self {
        Self {
            badge: badge.into(),
            title: title.into(),
            preset: Some(preset.into()),
            dsl: None,
            rarity: None,
            scale: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            sub_badge: None,
            yaw: 0.0,
            pitch: 0.0,
        }
    }

    pub fn with_rarity(mut self, hex: &str) -> Self {
        self.rarity = Some(hex.into());
        self
    }

    pub fn with_sub(mut self, sub: &str) -> Self {
        self.sub_badge = Some(sub.into());
        self
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UiHeaderSpec {
    pub title: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub pills: Vec<(String, String)>, // (label, accent_hex)
    #[serde(default)]
    pub bg_top: String,
    #[serde(default)]
    pub bg_bot: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UiTabBarSpec {
    pub tabs: Vec<String>,
    #[serde(default)]
    pub active: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UiFooterSpec {
    #[serde(default)]
    pub stats: Vec<(String, f32, String)>, // (label, 0..1, hex)
    #[serde(default)]
    pub cta_label: String,
    #[serde(default)]
    pub cta_color: String,
    #[serde(default)]
    pub sec_label: String,
    #[serde(default)]
    pub sec_color: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UiLayer {
    pub id: String,
    pub kind: String, // panel | button | bar | text | badge | icon3d
    #[serde(default = "default_true")]
    pub visible: bool,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub bg_top: String,
    #[serde(default)]
    pub bg_bot: String,
    #[serde(default)]
    pub border: String,
    #[serde(default)]
    pub fg: String,
    #[serde(default)]
    pub accent: String,
    #[serde(default)]
    pub cut_px: u32,
    #[serde(default)]
    pub value: f32,
    #[serde(default = "default_font_scale")]
    pub font_scale: u32,
    #[serde(default)]
    pub preset: Option<String>,
    #[serde(default)]
    pub dsl: Option<String>,
    #[serde(default = "default_true")]
    pub shadow: bool,
    #[serde(default)]
    pub radius_px: u32,
    #[serde(default)]
    pub yaw: f32,
    #[serde(default)]
    pub pitch: f32,
    #[serde(default)]
    pub image_b64: Option<String>,
    #[serde(default)]
    pub font_style: String, // "pixel" | "bold"
    #[serde(default)]
    pub pattern: String, // "" | "studs" | "stripes" | "rainbow"
    #[serde(default)]
    pub stroke_px: u32, // 0 = default 2px, 3..6 = thick cartoon outline
    #[serde(default)]
    pub sub_text: String, // optional top-right tag (e.g. "Secret", "God")
    #[serde(default)]
    pub anim: String, // "" | "bob" | "pulse" | "rainbow" | "hover"
    #[serde(default)]
    pub skew_px: i32, // horizontal parallelogram slant (Anime/Comic UI ribbons & buttons)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UiGridSpec {
    pub title: String,
    pub cols: u32,
    pub cell_w: u32,
    pub cell_h: u32,
    pub gap: u32,
    pub padding: u32,
    pub theme: UiTheme,
    #[serde(default)]
    pub canvas_w: Option<u32>,
    #[serde(default)]
    pub canvas_h: Option<u32>,
    #[serde(default)]
    pub header: Option<UiHeaderSpec>,
    #[serde(default)]
    pub tab_bar: Option<UiTabBarSpec>,
    #[serde(default)]
    pub footer: Option<UiFooterSpec>,
    #[serde(default)]
    pub cards: Vec<UiCardSpec>,
    #[serde(default)]
    pub layers: Vec<UiLayer>,
}
