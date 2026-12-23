// MeshForge Figma-Style UI Maker Data Structures & Theme Presets

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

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

    pub fn cozy_choco() -> Self {
        Self {
            name: "cozy_choco".into(),
            outer_bg: "#4a2515".into(),
            outer_border: "#2c150b".into(),
            outer_border_hi: "#ffb830".into(),
            card_bg_top: "#fff6e5".into(),
            card_bg_bot: "#f3dec0".into(),
            card_border: "#2c150b".into(),
            card_corner_accent: "#ff9d2e".into(),
            badge_fg: "#3a1c0e".into(),
            badge_outline: "#2c150b".into(),
            shadow_alpha: 0.40,
            corner_cut_px: 0,
            show_glow: false,
        }
    }

    pub fn cartoon_sim() -> Self {
        Self {
            name: "cartoon_sim".into(),
            outer_bg: "#2668d4".into(),
            outer_border: "#1d2a4d".into(),
            outer_border_hi: "#ffda3a".into(),
            card_bg_top: "#5ae846".into(),
            card_bg_bot: "#1fb82e".into(),
            card_border: "#24140b".into(),
            card_corner_accent: "#ffcb2b".into(),
            badge_fg: "#ffffff".into(),
            badge_outline: "#24140b".into(),
            shadow_alpha: 0.42,
            corner_cut_px: 0,
            show_glow: false,
        }
    }

    pub fn anime_jjs() -> Self {
        Self {
            name: "anime_jjs".into(),
            outer_bg: "#12101a".into(),
            outer_border: "#2a1b3d".into(),
            outer_border_hi: "#a855f7".into(),
            card_bg_top: "#221a33".into(),
            card_bg_bot: "#140f21".into(),
            card_border: "#3b235a".into(),
            card_corner_accent: "#22d3ee".into(),
            badge_fg: "#f5f3ff".into(),
            badge_outline: "#120a1c".into(),
            shadow_alpha: 0.52,
            corner_cut_px: 8,
            show_glow: true,
        }
    }

    pub fn horror_diegetic() -> Self {
        Self {
            name: "horror_diegetic".into(),
            outer_bg: "#141210".into(),
            outer_border: "#362b25".into(),
            outer_border_hi: "#991b1b".into(),
            card_bg_top: "#26201b".into(),
            card_bg_bot: "#171310".into(),
            card_border: "#453830".into(),
            card_corner_accent: "#b91c1c".into(),
            badge_fg: "#e7dccb".into(),
            badge_outline: "#120e0c".into(),
            shadow_alpha: 0.62,
            corner_cut_px: 4,
            show_glow: false,
        }
    }

    /// Official Roblox FontFace family URL + weight for modern non-slop typography.
    pub fn roblox_font_face(&self) -> (&'static str, &'static str) {
        match self.name.as_str() {
            "cozy_choco" | "cartoon_sim" | "roblox_sim" | "pastel_arcade" => {
                ("rbxasset://fonts/families/Nunito.json", "Enum.FontWeight.ExtraBold")
            }
            "anime_jjs" | "anime_emerald" | "cyber_hud" | "clean_pro" => {
                ("rbxasset://fonts/families/Montserrat.json", "Enum.FontWeight.ExtraBold")
            }
            "horror_diegetic" | "tactical_dark" | "rpg_bronze" | "pixel_armory" => {
                ("rbxasset://fonts/families/BuilderSans.json", "Enum.FontWeight.ExtraBold")
            }
            _ => ("rbxasset://fonts/families/Nunito.json", "Enum.FontWeight.ExtraBold"),
        }
    }

    /// Maps a DSL `font=` / `$font` token name to an official Roblox FontFace URL + weight.
    pub fn roblox_font_face_for_name(name: &str) -> Option<(&'static str, &'static str)> {
        let low = name.trim().to_ascii_lowercase();
        let tok = low.as_str();
        if tok.is_empty() || tok == "sans" {
            return None;
        }
        if tok.contains("nunito") {
            let w = if tok.contains("black") || tok.contains("heavy") { "Enum.FontWeight.Heavy" }
                else if tok.contains("semi") { "Enum.FontWeight.SemiBold" }
                else if tok.contains("regular") || tok.contains("normal") { "Enum.FontWeight.Regular" }
                else if tok.contains("bold") && !tok.contains("extra") { "Enum.FontWeight.Bold" }
                else { "Enum.FontWeight.ExtraBold" };
            return Some(("rbxasset://fonts/families/Nunito.json", w));
        }
        if tok.contains("fredoka") {
            return Some(("rbxasset://fonts/families/FredokaOne.json", "Enum.FontWeight.Regular"));
        }
        if tok.contains("montserrat") {
            let w = if tok.contains("black") || tok.contains("heavy") { "Enum.FontWeight.Heavy" }
                else if tok.contains("semi") { "Enum.FontWeight.SemiBold" }
                else if tok.contains("regular") || tok.contains("normal") { "Enum.FontWeight.Regular" }
                else if tok.contains("bold") && !tok.contains("extra") { "Enum.FontWeight.Bold" }
                else { "Enum.FontWeight.ExtraBold" };
            return Some(("rbxasset://fonts/families/Montserrat.json", w));
        }
        if tok.contains("builder") {
            return Some(("rbxasset://fonts/families/BuilderSans.json", "Enum.FontWeight.ExtraBold"));
        }
        if tok.contains("gotham") {
            return Some(("rbxasset://fonts/families/GothamSSm.json", "Enum.FontWeight.ExtraBold"));
        }
        if tok.contains("ubuntu") {
            return Some(("rbxasset://fonts/families/Ubuntu.json", "Enum.FontWeight.Bold"));
        }
        if tok.contains("source") {
            return Some(("rbxasset://fonts/families/SourceSansPro.json", "Enum.FontWeight.Bold"));
        }
        if tok.contains("serif") || tok.contains("merriweather") {
            return Some(("rbxasset://fonts/families/Merriweather.json", "Enum.FontWeight.Bold"));
        }
        if tok == "pixel" || tok == "arcade" {
            return Some(("rbxasset://fonts/families/PressStart2P.json", "Enum.FontWeight.Regular"));
        }
        None
    }

    /// Harmonic dark stroke color (never thick pure black #000000).
    pub fn harmonic_stroke_hex(&self) -> &str {
        match self.name.as_str() {
            "cozy_choco" | "roblox_sim" | "cartoon_sim" => "#2c150b",
            "anime_jjs" => "#1a1026",
            "horror_diegetic" => "#1c1613",
            _ => &self.badge_outline,
        }
    }

    /// Warm/harmonic drop-shadow hex for cartoon double-layer buttons/cards.
    pub fn cartoon_shadow_hex(&self) -> &str {
        match self.name.as_str() {
            "cozy_choco" | "roblox_sim" | "cartoon_sim" => "#3a1c0e",
            "anime_jjs" => "#0b0714",
            "horror_diegetic" => "#0d0a08",
            _ => "#181d2b",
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
            "cozy_choco" | "cozy" | "choco" => Some(Self::cozy_choco()),
            "cartoon_sim" | "cartoon" | "frontpage" => Some(Self::cartoon_sim()),
            "anime_jjs" | "jjs" | "jjk" => Some(Self::anime_jjs()),
            "horror_diegetic" | "horror" | "diegetic" => Some(Self::horror_diegetic()),
            _ => None,
        }
    }
}

#[allow(dead_code)]
pub fn list_ui_themes() -> Vec<UiTheme> {
    vec![
        UiTheme::cozy_choco(),
        UiTheme::cartoon_sim(),
        UiTheme::anime_jjs(),
        UiTheme::horror_diegetic(),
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
    #[serde(default = "default_scale")]
    pub opacity: f32, // 0.0..1.0 layer opacity
    #[serde(default)]
    pub blur_px: u32, // >0 enables frosted glassmorphism backdrop blur
    #[serde(default)]
    pub shadow_blur: u32, // >0 enables soft Gaussian-like drop shadow blur
    #[serde(default)]
    pub grad_angle: f32, // 0=vertical, 90=horizontal, 45=diagonal, <0=radial
    #[serde(default)]
    pub icon: String, // built-in 2D vector icon name
    #[serde(default)]
    pub state: String, // "" | normal | hover | pressed | disabled | active
    #[serde(default)]
    pub align: String, // "" | left | center | right
    #[serde(default)]
    pub extra: String, // slot qty/cooldown, input placeholder, skill_node parent id
    #[serde(default)]
    pub image_path: Option<String>, // local PNG path (e.g. Nano Banana / FigCraft piece)
    #[serde(default)]
    pub slice_center: Option<[i32; 4]>, // 9-slice [x0, y0, x1, y1] in source image pixels
    #[serde(default)]
    pub font_path: Option<String>, // optional local TTF/OTF vector font file
    #[serde(default)]
    pub asset_id: Option<String>, // direct rbxassetid://... or decal:... URL
    #[serde(default)]
    pub roblox_path: Option<String>, // exact dotted path for patch/restyle mode (e.g. "HUD.Currencies.CoinsRow")
    #[serde(default)]
    pub active: Option<bool>, // explicit Roblox GuiObject.Active override (non-interactive panels default false)
    #[serde(default)]
    pub scroll: String, // "" | "y" | "x" | "xy" -> native ScrollingFrame with AutomaticCanvasSize
    #[serde(default)]
    pub layout_kind: String, // "" | "hstack" | "vstack" | "grid" -> native UIListLayout / UIGridLayout
    #[serde(default)]
    pub layout_cols: u32, // column count for UIGridLayout
    #[serde(default)]
    pub layout_gap: u32, // gap px converted to Scale padding in UIListLayout/UIGridLayout
    #[serde(default)]
    pub layout_pad: u32, // inner pad px converted to UIPadding Scale
    #[serde(default)]
    pub component_name: Option<String>, // reusable component factory name (`component <Name>`)
    #[serde(default)]
    pub parent_id: Option<String>, // retained parent container ID for live Flexbox/Grid reflow
    #[serde(default)]
    pub justify: String, // "" | "start" | "center" | "end" | "between" | "stretch"
    #[serde(default)]
    pub align_items: String, // "" | "start" | "center" | "end" | "stretch"
    #[serde(default)]
    pub aspect_ratio: f32, // >0 locks w/h ratio during responsive reflow
    #[serde(default)]
    pub clip_children: bool, // overflow: hidden / ClipsDescendants
    #[serde(default)]
    pub font_px: f32, // >0 overrides discrete font_scale (1..6) with exact pixel size
    #[serde(default)]
    pub path_data: String, // SVG path commands ("M ... L ... Q ... C ... Z") for vector `path` widgets
    #[serde(default)]
    pub glow: String, // optional outer bloom/neon aura hex color ("#a855f7")
    #[serde(default)]
    pub glow_r: u32, // outer glow radius in px (0 => default 14px when glow != "")
    #[serde(default)]
    pub glow_op: f32, // outer glow opacity 0..1 (<=0 => default 0.55)
    #[serde(default)]
    pub rot_deg: f32, // clockwise rotation in degrees (maps 1:1 to Roblox GuiObject.Rotation)
    #[serde(default)]
    pub stroke_none: bool, // true when `stroke=0` explicitly disables border rendering
    #[serde(default)]
    pub role: String, // "" | "backdrop" | "fx" | "glow" | "chrome" (semantic hint for audit & auto-parenting)
    #[serde(default)]
    pub blend_mode: String, // "" | "screen" | "add" | "lighten" (for seamless glowing image/VFX compositing)
    #[serde(default)]
    pub text_stroke: f32, // 0 = auto outline, >0 = explicit AA text outline radius px, <0 = no outline
    #[serde(default)]
    pub text_border: String, // explicit text outline hex color ("#0f172a")
    #[serde(default)]
    pub glossy: Option<bool>, // explicit glossy highlight + 3D bottom lip override
    #[serde(default)]
    pub clickable: bool, // true -> export image/text/panel as ImageButton/TextButton with Active=true, AutoButtonColor=false
    #[serde(default)]
    pub tint: String, // optional hex color tint multiplied onto image RGB (maps to Roblox ImageColor3)
    #[serde(default)]
    pub stroke_explicit: bool, // true when `stroke=N` was explicitly declared in DSL
    #[serde(default)]
    pub radius_explicit: bool, // true when `r=`/`rad=`/`radius=` was explicitly declared in DSL
    #[serde(default)]
    pub shadow_explicit: bool, // true when `shadow=`/`sblur=` was explicitly declared in DSL
    #[serde(default)]
    pub bevel: bool, // true when `bevel=true` / `inner_bevel=true` explicitly requests InnerBevel
    #[serde(default)]
    pub anchor: String, // declared anchor (`tl|tc|tr|ml|c|mr|bl|bc|br|fill`) for HUD corner pinning
    #[serde(default)]
    pub image_scale: String, // "" (default "fit") | "fit" | "crop" | "stretch" | "tile" | "slice"
    #[serde(default)]
    pub slice_scale: f32, // Roblox SliceScale multiplier (<=0 defaults to 1.0)
    #[serde(default)]
    pub slice_insets: bool, // true when slice_center holds [left, top, right, bottom] border insets
    #[serde(default)]
    pub viewbox: Option<[f32; 4]>, // optional SVG viewBox [x, y, w, h] mapping path_data into node (w, h)
    #[serde(default)]
    pub lip: String, // optional Front-Page 3D bottom lip hex color (`lip=#hex`)
    #[serde(default)]
    pub hide_on_touch: bool, // true -> hide keycaps/desktop hints on touch-only mobile devices
    #[serde(default)]
    pub auto_w: bool, // true -> `w=auto` snug width computed from real text metrics + padding
    #[serde(default)]
    pub auto_h: bool, // true -> `h=auto` snug height computed from real text metrics + padding
    #[serde(default)]
    pub child_anchor: String, // relative anchor inside `zstack`/`overlay` (`tl|tr|bl|br|center|...`)
    #[serde(default)]
    pub child_off: Option<[i32; 2]>, // relative pixel offset inside `zstack`/`overlay` (allows protruding badges)
    #[serde(default)]
    pub rim: String, // optional thin luminous inner rim hex color (`rim=#hex`) inside outer border
    #[serde(default)]
    pub flex_w: bool, // true when width is flex-managed by parent hstack/vstack
    #[serde(default)]
    pub flex_h: bool, // true when height is flex-managed by parent hstack/vstack
    #[serde(default)]
    pub action: String, // declarative interaction: "open:<Modal>" | "close" | "toggle:<Modal>" | "tab:<grp>:<page>" | custom
    #[serde(default)]
    pub tab_group: String, // optional tab group name shared by tab buttons & tab pages
    #[serde(default)]
    pub tab_page: String, // optional page ID on a tab content container
    #[serde(default)]
    pub hotkey: String, // optional Roblox KeyCode name (e.g. "B", "M", "Tab")
    #[serde(default)]
    pub start_hidden: bool, // true -> lay out & export to Roblox with Visible=false, skip in static 2D PNG preview
}

/// Parses optional alpha from `transparent`/`none`, `#RRGGBBAA`, or `#RGBA` (returns 0.0..=1.0; opaque hex -> 1.0).
pub fn hex_alpha_f32(s: &str) -> f32 {
    let t = s.trim();
    if t.is_empty() {
        return 1.0;
    }
    if t.eq_ignore_ascii_case("transparent") || t.eq_ignore_ascii_case("none") {
        return 0.0;
    }
    let b = t.trim_start_matches('#').as_bytes();
    let nib = |c: u8| -> Option<u8> {
        match c {
            b'0'..=b'9' => Some(c - b'0'),
            b'a'..=b'f' => Some(c - b'a' + 10),
            b'A'..=b'F' => Some(c - b'A' + 10),
            _ => None,
        }
    };
    if b.len() == 8 {
        if let (Some(hi), Some(lo)) = (nib(b[6]), nib(b[7])) {
            return ((hi << 4) | lo) as f32 / 255.0;
        }
    } else if b.len() == 4 {
        if let Some(a) = nib(b[3]) {
            return ((a << 4) | a) as f32 / 255.0;
        }
    }
    1.0
}

impl UiLayer {
    pub fn new(id: &str, kind: &str, x: i32, y: i32, w: i32, h: i32) -> Self {
        Self {
            id: id.into(),
            kind: kind.into(),
            visible: true,
            x,
            y,
            w,
            h,
            text: String::new(),
            bg_top: String::new(),
            bg_bot: String::new(),
            border: String::new(),
            fg: "#ffffff".into(),
            accent: String::new(),
            cut_px: 0,
            value: 0.75,
            font_scale: 3,
            preset: None,
            dsl: None,
            shadow: true,
            radius_px: 8,
            yaw: 0.0,
            pitch: 0.0,
            image_b64: None,
            font_style: "sans".into(),
            pattern: String::new(),
            stroke_px: 2,
            sub_text: String::new(),
            anim: String::new(),
            skew_px: 0,
            opacity: 1.0,
            blur_px: 0,
            shadow_blur: 0,
            grad_angle: 0.0,
            icon: String::new(),
            state: String::new(),
            align: String::new(),
            extra: String::new(),
            image_path: None,
            slice_center: None,
            font_path: None,
            asset_id: None,
            roblox_path: None,
            active: None,
            scroll: String::new(),
            layout_kind: String::new(),
            layout_cols: 0,
            layout_gap: 0,
            layout_pad: 0,
            component_name: None,
            parent_id: None,
            justify: String::new(),
            align_items: String::new(),
            aspect_ratio: 0.0,
            clip_children: false,
            font_px: 0.0,
            path_data: String::new(),
            glow: String::new(),
            glow_r: 0,
            glow_op: 0.0,
            rot_deg: 0.0,
            stroke_none: false,
            role: String::new(),
            blend_mode: String::new(),
            text_stroke: 0.0,
            text_border: String::new(),
            glossy: None,
            clickable: false,
            tint: String::new(),
            stroke_explicit: false,
            radius_explicit: false,
            shadow_explicit: false,
            bevel: false,
            anchor: String::new(),
            image_scale: String::new(),
            slice_scale: 0.0,
            slice_insets: false,
            viewbox: None,
            lip: String::new(),
            hide_on_touch: false,
            auto_w: false,
            auto_h: false,
            child_anchor: String::new(),
            child_off: None,
            rim: String::new(),
            flex_w: false,
            flex_h: false,
            action: String::new(),
            tab_group: String::new(),
            tab_page: String::new(),
            hotkey: String::new(),
            start_hidden: false,
        }
    }

    /// Background fill alpha extracted from `bg_top`/`bg_bot` (`transparent`, `#00000000`, `#RRGGBBAA`, `#RGBA`).
    #[inline]
    pub fn bg_alpha(&self) -> f32 {
        if self.bg_top.is_empty() {
            return 1.0;
        }
        let a_top = hex_alpha_f32(&self.bg_top);
        if self.bg_bot.is_empty() {
            a_top
        } else {
            (a_top + hex_alpha_f32(&self.bg_bot)) * 0.5
        }
    }

    /// Returns true when the layer explicitly declares a fully transparent background (`bg=transparent`, `bg=none`, `bg=#00000000`, or `#RRGGBB00`).
    #[inline]
    pub fn has_transparent_bg(&self) -> bool {
        !self.bg_top.is_empty() && self.bg_alpha() <= 0.001
    }

    /// Effective image scale mode (defaults to `"slice"` when `slice_center` is set, otherwise `"fit"` matching Roblox `ScaleType.Fit`).
    #[inline]
    pub fn effective_image_scale(&self) -> &str {
        if self.slice_center.is_some() && self.image_scale.is_empty() {
            return "slice";
        }
        match self.image_scale.trim().to_ascii_lowercase().as_str() {
            "crop" | "cover" => "crop",
            "stretch" => "stretch",
            "tile" => "tile",
            "slice" | "9slice" => "slice",
            _ => "fit",
        }
    }

    /// Resolves `slice_center` to Roblox `[x0, y0, x1, y1]` pixel coordinates given source image `(iw, ih)`.
    /// Supports both `[x0, y0, x1, y1]` (`x1 > x0 && y1 > y0`) and `[left, top, right, bottom]` insets (`slice_insets` or `x1 <= x0 || y1 <= y0`).
    pub fn resolve_slice_center(&self, iw: i32, ih: i32) -> Option<[i32; 4]> {
        let sl = self.slice_center?;
        let use_insets = self.slice_insets || sl[2] <= sl[0] || sl[3] <= sl[1];
        if use_insets && iw > 2 && ih > 2 {
            let l = sl[0].clamp(0, iw - 2);
            let t = sl[1].clamp(0, ih - 2);
            let r = sl[2].clamp(0, iw - 1);
            let b = sl[3].clamp(0, ih - 1);
            let x1 = (iw - r).max(l + 1).min(iw);
            let y1 = (ih - b).max(t + 1).min(ih);
            Some([l, t, x1, y1])
        } else {
            Some(sl)
        }
    }

    /// Resolves Roblox `SliceScale` multiplier matching `ui_exec` 1:1:
    /// - Explicit `slice_scale > 0.001` honors exact numeric override.
    /// - `slice_scale <= 0.0` (`auto` / omitted) scales proportionally to `min(w / iw, h / ih, 1.0)`
    ///   and guards against 9-slice insets exceeding 72% of widget dimensions.
    pub fn resolve_slice_scale(&self, iw: i32, ih: i32) -> f32 {
        if self.slice_scale > 0.001 {
            return self.slice_scale.clamp(0.05, 8.0);
        }
        let (eff_iw, eff_ih) = if iw > 0 && ih > 0 {
            (iw, ih)
        } else if let Some([x0, y0, x1, y1]) = self.slice_center {
            if !self.slice_insets && x1 > x0 && y1 > y0 {
                (x0 + x1, y0 + y1)
            } else {
                (0, 0)
            }
        } else {
            (0, 0)
        };
        if eff_iw <= 0 || eff_ih <= 0 || self.w <= 0 || self.h <= 0 {
            return 1.0;
        }
        let mut s = (self.w as f32 / eff_iw as f32)
            .min(self.h as f32 / eff_ih as f32)
            .min(1.0);
        if let Some([x0, y0, x1, y1]) = self.resolve_slice_center(eff_iw, eff_ih) {
            let hb = (x0 + (eff_iw - x1).max(0)) as f32;
            let vb = (y0 + (eff_ih - y1).max(0)) as f32;
            if hb > 0.0 && hb * s > self.w as f32 * 0.72 {
                s = s.min((self.w as f32 * 0.72) / hb);
            }
            if vb > 0.0 && vb * s > self.h as f32 * 0.72 {
                s = s.min((self.h as f32 * 0.72) / vb);
            }
        }
        s.clamp(0.05, 1.0)
    }

    /// Effective font height in pixels: honors exact `font_px > 0`, otherwise falls back to `font_scale`.
    #[inline]
    pub fn effective_font_px(&self) -> f32 {
        if self.font_px > 0.5 {
            self.font_px.clamp(6.0, 240.0)
        } else if self.font_style == "pixel" {
            (self.font_scale.clamp(1, 6) * 7) as f32
        } else {
            super::font::ttf_px_h(self.font_scale.clamp(1, 6) as i32)
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UiFormatPreset {
    pub id: String,
    pub label: String,
    pub width: u32,
    pub height: u32,
    pub safe_pad: u32,
    pub recommended_cols: u32,
}

pub fn list_ui_formats() -> Vec<UiFormatPreset> {
    vec![
        UiFormatPreset { id: "desktop_16_9".into(), label: "Desktop 16:9 (1920x1080)".into(), width: 1920, height: 1080, safe_pad: 24, recommended_cols: 6 },
        UiFormatPreset { id: "hd_720".into(), label: "HD Game HUD (1280x720)".into(), width: 1280, height: 720, safe_pad: 18, recommended_cols: 5 },
        UiFormatPreset { id: "mobile_portrait".into(), label: "Mobile Portrait 9:16 (1080x1920)".into(), width: 1080, height: 1920, safe_pad: 44, recommended_cols: 3 },
        UiFormatPreset { id: "mobile_landscape".into(), label: "Mobile Landscape (1600x720)".into(), width: 1600, height: 720, safe_pad: 48, recommended_cols: 5 },
        UiFormatPreset { id: "tablet_4_3".into(), label: "Tablet 4:3 (1024x768)".into(), width: 1024, height: 768, safe_pad: 20, recommended_cols: 4 },
        UiFormatPreset { id: "square_card".into(), label: "Square Card / Social (1024x1024)".into(), width: 1024, height: 1024, safe_pad: 20, recommended_cols: 3 },
        UiFormatPreset { id: "steam_capsule".into(), label: "Steam Capsule (616x353)".into(), width: 616, height: 353, safe_pad: 14, recommended_cols: 3 },
        UiFormatPreset { id: "roblox_thumb".into(), label: "Roblox Thumbnail (1280x720)".into(), width: 1280, height: 720, safe_pad: 24, recommended_cols: 4 },
    ]
}

pub fn get_ui_format(name: &str) -> Option<UiFormatPreset> {
    let key = name.trim().to_lowercase();
    list_ui_formats().into_iter().find(|f| f.id == key || match key.as_str() {
        "desktop" | "16:9" | "1080p" => f.id == "desktop_16_9",
        "720p" | "hud" => f.id == "hd_720",
        "mobile" | "portrait" | "9:16" => f.id == "mobile_portrait",
        "landscape" | "phone_land" => f.id == "mobile_landscape",
        "tablet" | "4:3" => f.id == "tablet_4_3",
        "square" | "1:1" => f.id == "square_card",
        "steam" | "capsule" => f.id == "steam_capsule",
        "thumb" | "thumbnail" => f.id == "roblox_thumb",
        _ => false,
    })
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UiComponentDef {
    #[serde(default)]
    pub params: Vec<(String, String)>,
    pub body: String,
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
    #[serde(default)]
    pub format: Option<String>,
    #[serde(default)]
    pub layout_mode: String, // "" (auto) | "hud_fullscreen" | "modal_centered"
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub tokens: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub components: HashMap<String, UiComponentDef>,
}

impl UiGridSpec {
    pub fn apply_format(&mut self, fmt_name: &str) -> bool {
        let Some(fmt) = get_ui_format(fmt_name) else { return false; };
        let (old_w, old_h) = super::compute_ui_dimensions(self);
        let sx = fmt.width as f32 / old_w.max(1) as f32;
        let sy = fmt.height as f32 / old_h.max(1) as f32;
        let s_min = sx.min(sy);
        self.canvas_w = Some(fmt.width);
        self.canvas_h = Some(fmt.height);
        self.format = Some(fmt.id.clone());
        self.padding = fmt.safe_pad.clamp(8, 48);
        if !self.cards.is_empty() {
            self.cols = fmt.recommended_cols.min(self.cards.len().max(1) as u32).clamp(1, 12);
            let avail_w = fmt.width.saturating_sub(self.padding * 2 + self.gap * self.cols.saturating_sub(1));
            let cell = (avail_w / self.cols.max(1)).clamp(96, 360);
            self.cell_w = cell;
            self.cell_h = cell;
        }
        let orig_dims: Vec<(i32, i32)> = self.layers.iter().map(|l| (l.w, l.h)).collect();
        for l in &mut self.layers {
            l.x = (l.x as f32 * sx).round() as i32;
            l.y = (l.y as f32 * sy).round() as i32;
            l.w = (l.w as f32 * sx).round().max(16.0) as i32;
            l.h = (l.h as f32 * sy).round().max(12.0) as i32;
            l.radius_px = (l.radius_px as f32 * s_min).round() as u32;
            if !l.stroke_none && l.stroke_px > 0 {
                l.stroke_px = (l.stroke_px as f32 * s_min).round().max(1.0) as u32;
            }
            l.skew_px = (l.skew_px as f32 * sx).round() as i32;
            if l.font_px > 0.5 {
                l.font_px = (l.font_px * s_min).clamp(8.0, 240.0);
            } else if l.font_scale > 0 {
                l.font_scale = ((l.font_scale as f32 * s_min).round() as u32).clamp(1, 6);
            }
        }
        super::layout::resolve_retained_layouts(self);
        for (l, (ow_l, oh_l)) in self.layers.iter_mut().zip(orig_dims.into_iter()) {
            let has_path = !l.path_data.is_empty() || (l.kind == "path" && !l.text.is_empty());
            if !has_path || l.viewbox.is_some() {
                continue;
            }
            let psx = if ow_l > 0 { l.w as f32 / ow_l as f32 } else { sx };
            let psy = if oh_l > 0 { l.h as f32 / oh_l as f32 } else { sy };
            if (psx - 1.0).abs() > 1e-4 || (psy - 1.0).abs() > 1e-4 {
                if !l.path_data.is_empty() {
                    l.path_data = super::ttf::scale_svg_path_data(&l.path_data, psx, psy);
                } else if l.kind == "path" && !l.text.is_empty() {
                    l.text = super::ttf::scale_svg_path_data(&l.text, psx, psy);
                }
            }
        }
        true
    }

    pub fn display_order(&self) -> Option<i32> {
        self.tokens.get("__display_order").and_then(|s| s.trim().parse::<i32>().ok())
    }

    pub fn set_display_order(&mut self, order: i32) {
        self.tokens.insert("__display_order".into(), order.to_string());
    }

    pub fn peer_guis(&self) -> Vec<(String, i32)> {
        self.tokens
            .get("__peer_guis")
            .map(|raw| {
                raw.split(';')
                    .filter_map(|item| {
                        let (n, o) = item.split_once('=')?;
                        Some((n.trim().to_string(), o.trim().parse::<i32>().ok()?))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn add_peer_gui(&mut self, name: &str, order: i32) {
        let mut peers = self.peer_guis();
        peers.retain(|(n, _)| !n.eq_ignore_ascii_case(name));
        peers.push((name.to_string(), order));
        let enc = peers
            .into_iter()
            .map(|(n, o)| format!("{}={}", n.replace([';', '='], "_"), o))
            .collect::<Vec<_>>()
            .join(";");
        self.tokens.insert("__peer_guis".into(), enc);
    }

    /// Optional preview-only backdrop image path (`ui_exec` PNG preview ONLY; never exported to `.rbxmx`/`.luau`).
    pub fn preview_bg(&self) -> Option<&str> {
        self.tokens.get("__preview_bg").map(|s| s.as_str()).filter(|s| !s.trim().is_empty())
    }

    pub fn set_preview_bg(&mut self, path: Option<&str>) {
        match path.map(|s| s.trim()).filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("none")) {
            Some(p) => { self.tokens.insert("__preview_bg".into(), p.to_string()); }
            None => { self.tokens.remove("__preview_bg"); }
        }
    }

    pub fn preview_blur(&self) -> u32 {
        self.tokens
            .get("__preview_blur")
            .and_then(|s| s.trim().parse::<u32>().ok())
            .unwrap_or(0)
            .min(24)
    }

    pub fn set_preview_blur(&mut self, blur: u32) {
        if blur == 0 {
            self.tokens.remove("__preview_blur");
        } else {
            self.tokens.insert("__preview_blur".into(), blur.min(24).to_string());
        }
    }

    /// Resolves the effective Roblox `THEME_FONT` URL + weight, honoring `ui font=...`, `token $font ...`,
    /// or the dominant explicit font family declared on layers before falling back to `self.theme`.
    pub fn resolve_roblox_font_face(&self) -> (&'static str, &'static str) {
        if let Some(f) = self.tokens.get("__font").and_then(|s| UiTheme::roblox_font_face_for_name(s)) {
            return f;
        }
        if let Some(f) = self.tokens.get("font").and_then(|s| UiTheme::roblox_font_face_for_name(s)) {
            return f;
        }
        let mut counts: std::collections::HashMap<(&'static str, &'static str), usize> = std::collections::HashMap::new();
        let mut best: Option<((&'static str, &'static str), usize)> = None;
        for l in &self.layers {
            if !l.visible { continue; }
            if let Some(pair) = UiTheme::roblox_font_face_for_name(&l.font_style) {
                let c = counts.entry(pair).or_insert(0);
                *c += 1;
                if best.map(|(_, bc)| *c > bc).unwrap_or(true) {
                    best = Some((pair, *c));
                }
            }
        }
        if let Some((pair, _)) = best {
            return pair;
        }
        self.theme.roblox_font_face()
    }
}

/// True when `text` is a standalone close glyph (`✕`, `×`, `✖`, `✗`, `✘`, `⨯`, `╳`) that renders as tofu `▯` in Roblox fonts.
pub fn is_close_glyph_text(text: &str) -> bool {
    matches!(text.trim(), "✕" | "×" | "✖" | "✗" | "✘" | "⨯" | "╳")
}
