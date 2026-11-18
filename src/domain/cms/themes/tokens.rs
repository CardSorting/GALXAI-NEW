// [LAYER: DOMAIN]
//! Theme design-token value objects: semantic color palettes, typography scales,
//! and responsive layout/geometry specifications (0% I/O).

use serde::{Deserialize, Serialize};

/// Semantic color palette tokens with primary and alternate-mode surface support.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeColorPalette {
    pub bg: String,
    pub surface: String,
    pub surface_2: String,
    pub border: String,
    pub text: String,
    pub muted: String,
    pub accent: String,
    pub accent_secondary: String,
    pub accent_solid: String,
    pub hero_title_start: String,
    pub hero_title_end: String,
    pub alt_bg: String,
    pub alt_surface: String,
    pub alt_surface_2: String,
    pub alt_border: String,
    pub alt_text: String,
    pub alt_muted: String,
    /// Legacy compatibility token ("light" | "paper" | "dark").
    pub surface_mode: String,
    /// Legacy compatibility accent token ("indigo" | "emerald" | "rose" | "amber" | "violet").
    pub accent_key: String,
}

impl Default for ThemeColorPalette {
    fn default() -> Self {
        Self {
            bg: "#080c14".to_string(),
            surface: "#101726".to_string(),
            surface_2: "rgba(15,23,42,0.78)".to_string(),
            border: "rgba(148,163,184,0.18)".to_string(),
            text: "#f1f5f9".to_string(),
            muted: "#94a3b8".to_string(),
            accent: "#38bdf8".to_string(),
            accent_secondary: "#818cf8".to_string(),
            accent_solid: "#4f46e5".to_string(),
            hero_title_start: "#ffffff".to_string(),
            hero_title_end: "#cbd5e1".to_string(),
            alt_bg: "#f8fafc".to_string(),
            alt_surface: "#ffffff".to_string(),
            alt_surface_2: "rgba(241,245,249,0.9)".to_string(),
            alt_border: "rgba(15,23,42,0.12)".to_string(),
            alt_text: "#0f172a".to_string(),
            alt_muted: "#475569".to_string(),
            surface_mode: "dark".to_string(),
            accent_key: "indigo".to_string(),
        }
    }
}

/// Self-contained typography stack & modular type-scale tokens (CSP-safe, no external font CDNs).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeTypography {
    pub heading_font: String,
    pub body_font: String,
    pub mono_font: String,
    /// Legacy compatibility font preset ("sans" | "serif" | "mono").
    pub font_preset: String,
    pub base_size_px: u16,
    /// Modular heading scale ratio in thousandths (e.g. 1250 = 1.25x).
    pub scale_ratio_milli: u16,
    pub heading_weight: u16,
    /// Body line-height in thousandths (e.g. 1600 = 1.6).
    pub line_height_milli: u16,
}

impl Default for ThemeTypography {
    fn default() -> Self {
        Self {
            heading_font:
                "ui-sans-serif, -apple-system, BlinkMacSystemFont, \"Segoe UI\", Roboto, sans-serif"
                    .to_string(),
            body_font:
                "ui-sans-serif, -apple-system, BlinkMacSystemFont, \"Segoe UI\", Roboto, sans-serif"
                    .to_string(),
            mono_font: "ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace"
                .to_string(),
            font_preset: "sans".to_string(),
            base_size_px: 16,
            scale_ratio_milli: 1250,
            heading_weight: 700,
            line_height_milli: 1600,
        }
    }
}

/// Layout architecture, structural chrome, spacing, borders, and responsive breakpoints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeVisualTokens {
    /// "showcase" | "editorial" | "docs" | "garden" | "split_hero" | "magazine" | "storefront_grid" | "studio_bento"
    pub layout_mode: String,
    /// "sticky_glass" | "minimal_border" | "centered_editorial" | "bold_bar"
    pub header_style: String,
    /// "columns" | "minimal" | "editorial_colophon"
    pub footer_style: String,
    /// "card_elevated" | "split_asymmetric" | "masthead_rule" | "aurora_spotlight"
    pub hero_style: String,
    /// "compact" | "comfortable" | "airy"
    pub density: String,
    /// "sharp" | "rounded" | "pill"
    pub radius_preset: String,
    pub radius_card_px: u16,
    pub radius_hero_px: u16,
    pub radius_button_px: u16,
    pub border_width_px: u8,
    /// "none" | "soft" | "crisp_offset" | "deep_glow"
    pub shadow_style: String,
    pub max_width_px: u16,
    pub grid_min_col_px: u16,
    pub mobile_bp_px: u16,
    pub tablet_bp_px: u16,
    pub desktop_bp_px: u16,
    pub aspect_ratio_hero: String,
    pub aspect_ratio_card: String,
}

impl Default for ThemeVisualTokens {
    fn default() -> Self {
        Self {
            layout_mode: "showcase".to_string(),
            header_style: "sticky_glass".to_string(),
            footer_style: "columns".to_string(),
            hero_style: "card_elevated".to_string(),
            density: "comfortable".to_string(),
            radius_preset: "rounded".to_string(),
            radius_card_px: 14,
            radius_hero_px: 18,
            radius_button_px: 10,
            border_width_px: 1,
            shadow_style: "soft".to_string(),
            max_width_px: 1080,
            grid_min_col_px: 290,
            mobile_bp_px: 520,
            tablet_bp_px: 780,
            desktop_bp_px: 1120,
            aspect_ratio_hero: "16 / 9".to_string(),
            aspect_ratio_card: "4 / 3".to_string(),
        }
    }
}
