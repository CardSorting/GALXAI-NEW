// [LAYER: DOMAIN]
//! Pure validation, CSS-injection sanitization, WCAG AA contrast verification,
//! and schema migration for microsite themes (0% I/O).

use chrono::Utc;

use crate::domain::cms::themes::binding::ThemeUserOverrides;
use crate::domain::cms::themes::manifest::{
    ThemeManifest, ThemeSemVer, ENGINE_COMPAT_VERSION, THEME_SCHEMA_VERSION_CURRENT,
};
use crate::domain::cms::themes::responses::ThemeCompatibilityStatus;
use crate::domain::cms::themes::templates::{ThemeCategory, ThemeComponentSpec, ThemePageTemplate};
use crate::domain::cms::themes::tokens::{ThemeColorPalette, ThemeTypography, ThemeVisualTokens};
use crate::domain::errors::FabricError;

pub const ALLOWED_LAYOUT_MODES: &[&str] = &[
    "showcase",
    "editorial",
    "docs",
    "garden",
    "split_hero",
    "magazine",
    "storefront_grid",
    "studio_bento",
];
pub const ALLOWED_HEADER_STYLES: &[&str] = &[
    "sticky_glass",
    "minimal_border",
    "centered_editorial",
    "bold_bar",
];
pub const ALLOWED_FOOTER_STYLES: &[&str] = &["columns", "minimal", "editorial_colophon"];
pub const ALLOWED_HERO_STYLES: &[&str] = &[
    "card_elevated",
    "split_asymmetric",
    "masthead_rule",
    "aurora_spotlight",
];
pub const ALLOWED_DENSITIES: &[&str] = &["compact", "comfortable", "airy"];
pub const ALLOWED_RADIUS_PRESETS: &[&str] = &["sharp", "rounded", "pill"];
pub const ALLOWED_SHADOW_STYLES: &[&str] = &["none", "soft", "crisp_offset", "deep_glow"];
pub const ALLOWED_SURFACE_MODES: &[&str] = &["light", "paper", "dark"];
pub const ALLOWED_FONT_PRESETS: &[&str] = &["sans", "serif", "mono"];
pub const ALLOWED_ACCENT_KEYS: &[&str] = &["indigo", "emerald", "rose", "amber", "violet"];

pub const ALL_OVERRIDABLE_FIELDS: &[&str] = &[
    "site_title",
    "subtitle",
    "accent",
    "accent_secondary",
    "accent_solid",
    "bg",
    "surface",
    "text",
    "muted",
    "surface_mode",
    "accent_key",
    "font_preset",
    "radius_preset",
    "layout_mode",
    "header_style",
    "footer_style",
    "density",
    "default_locale",
    "enabled_locales",
];

pub fn validate_theme_id(raw: &str) -> Result<(), FabricError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return Err(FabricError::BadRequest(
            "theme_id must be between 1 and 64 characters".to_string(),
        ));
    }
    if trimmed.starts_with('-') || trimmed.ends_with('-') || trimmed.contains("--") {
        return Err(FabricError::BadRequest(format!(
            "theme_id '{trimmed}' cannot start/end with '-' or contain '--'"
        )));
    }
    if !trimmed
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(FabricError::BadRequest(format!(
            "theme_id '{trimmed}' must use lowercase ASCII letters, digits, or '-'"
        )));
    }
    Ok(())
}

pub fn validate_css_token_value(field: &str, raw: &str) -> Result<(), FabricError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 160 {
        return Err(FabricError::BadRequest(format!(
            "theme token '{field}' must be between 1 and 160 characters"
        )));
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err(FabricError::BadRequest(format!(
            "theme token '{field}' contains control characters"
        )));
    }
    let lower = trimmed.to_ascii_lowercase();
    for forbidden in [
        ";",
        "{",
        "}",
        "<",
        ">",
        "\\",
        "/*",
        "*/",
        "@import",
        "expression(",
        "url(",
        "javascript:",
    ] {
        if lower.contains(forbidden) {
            return Err(FabricError::BadRequest(format!(
                "theme token '{field}' contains disallowed CSS construct '{forbidden}'"
            )));
        }
    }
    Ok(())
}

pub fn validate_hex_color(field: &str, raw: &str) -> Result<(u8, u8, u8), FabricError> {
    validate_css_token_value(field, raw)?;
    let trimmed = raw.trim();
    let Some(hex) = trimmed.strip_prefix('#') else {
        return Err(FabricError::BadRequest(format!(
            "color token '{field}' ('{trimmed}') must be a #RRGGBB hex color"
        )));
    };
    if hex.len() != 6 {
        return Err(FabricError::BadRequest(format!(
            "color token '{field}' ('{trimmed}') must use 6-digit #RRGGBB hex"
        )));
    }
    let r = u8::from_str_radix(&hex[0..2], 16)
        .map_err(|_| FabricError::BadRequest(format!("invalid hex red in '{field}'")))?;
    let g = u8::from_str_radix(&hex[2..4], 16)
        .map_err(|_| FabricError::BadRequest(format!("invalid hex green in '{field}'")))?;
    let b = u8::from_str_radix(&hex[4..6], 16)
        .map_err(|_| FabricError::BadRequest(format!("invalid hex blue in '{field}'")))?;
    Ok((r, g, b))
}

fn validate_color_or_rgba(field: &str, raw: &str) -> Result<(), FabricError> {
    validate_css_token_value(field, raw)?;
    let trimmed = raw.trim();
    if trimmed.starts_with('#') {
        let _ = validate_hex_color(field, trimmed)?;
        return Ok(());
    }
    if trimmed.starts_with("rgba(") && trimmed.ends_with(')') {
        let inner = &trimmed[5..trimmed.len() - 1];
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() == 4
            && parts[0..3].iter().all(|p| p.parse::<u8>().is_ok())
            && parts[3]
                .parse::<f64>()
                .is_ok_and(|a| (0.0..=1.0).contains(&a))
        {
            return Ok(());
        }
    }
    Err(FabricError::BadRequest(format!(
        "color token '{field}' must be #RRGGBB or rgba(r,g,b,a)"
    )))
}

fn channel_luminance(c: u8) -> f64 {
    let s = f64::from(c) / 255.0;
    if s <= 0.03928 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

pub fn relative_luminance(rgb: (u8, u8, u8)) -> f64 {
    0.2126 * channel_luminance(rgb.0)
        + 0.7152 * channel_luminance(rgb.1)
        + 0.0722 * channel_luminance(rgb.2)
}

/// Computes WCAG 2.1 contrast ratio in thousandths (e.g. 4500 = 4.5:1 AA minimum).
pub fn wcag_contrast_ratio_milli(fg_hex: &str, bg_hex: &str) -> Option<u32> {
    let fg = validate_hex_color("fg", fg_hex).ok()?;
    let bg = validate_hex_color("bg", bg_hex).ok()?;
    let l1 = relative_luminance(fg);
    let l2 = relative_luminance(bg);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    let ratio = (hi + 0.05) / (lo + 0.05);
    Some((ratio * 1000.0).round() as u32)
}

fn check_allowed(field: &str, val: &str, allowed: &[&str]) -> Result<(), FabricError> {
    if allowed.contains(&val) {
        Ok(())
    } else {
        Err(FabricError::BadRequest(format!(
            "invalid {field} '{val}' (allowed: {})",
            allowed.join(", ")
        )))
    }
}

pub fn validate_theme_manifest(manifest: &ThemeManifest) -> Result<(), FabricError> {
    validate_theme_id(&manifest.theme_id)?;
    if manifest.name.trim().is_empty() || manifest.name.len() > 80 {
        return Err(FabricError::BadRequest(
            "theme name must be between 1 and 80 characters".to_string(),
        ));
    }
    if manifest.schema_version != THEME_SCHEMA_VERSION_CURRENT {
        return Err(FabricError::BadRequest(format!(
            "unsupported theme schema_version {} (expected {})",
            manifest.schema_version, THEME_SCHEMA_VERSION_CURRENT
        )));
    }
    let _ = ThemeSemVer::parse(&manifest.version)?;
    let min_engine = ThemeSemVer::parse(&manifest.min_engine_version)?;
    let current_engine = ThemeSemVer::parse(ENGINE_COMPAT_VERSION)?;
    if min_engine.major > current_engine.major || min_engine > current_engine {
        return Err(FabricError::BadRequest(format!(
            "theme requires engine {min_engine} which exceeds current engine {current_engine}"
        )));
    }

    let p = &manifest.palette;
    for (name, val) in [
        ("palette.bg", &p.bg),
        ("palette.surface", &p.surface),
        ("palette.text", &p.text),
        ("palette.muted", &p.muted),
        ("palette.accent", &p.accent),
        ("palette.accent_secondary", &p.accent_secondary),
        ("palette.accent_solid", &p.accent_solid),
        ("palette.hero_title_start", &p.hero_title_start),
        ("palette.hero_title_end", &p.hero_title_end),
        ("palette.alt_bg", &p.alt_bg),
        ("palette.alt_surface", &p.alt_surface),
        ("palette.alt_text", &p.alt_text),
        ("palette.alt_muted", &p.alt_muted),
    ] {
        let _ = validate_hex_color(name, val)?;
    }
    validate_color_or_rgba("palette.surface_2", &p.surface_2)?;
    validate_color_or_rgba("palette.border", &p.border)?;
    validate_color_or_rgba("palette.alt_surface_2", &p.alt_surface_2)?;
    validate_color_or_rgba("palette.alt_border", &p.alt_border)?;
    check_allowed(
        "palette.surface_mode",
        &p.surface_mode,
        ALLOWED_SURFACE_MODES,
    )?;
    check_allowed("palette.accent_key", &p.accent_key, ALLOWED_ACCENT_KEYS)?;

    if wcag_contrast_ratio_milli(&p.text, &p.bg).is_none_or(|c| c < 4500) {
        return Err(FabricError::BadRequest(format!(
            "theme '{}' fails WCAG AA contrast (>= 4.5:1) between palette.text and palette.bg",
            manifest.theme_id
        )));
    }
    if wcag_contrast_ratio_milli(&p.text, &p.surface).is_none_or(|c| c < 4500) {
        return Err(FabricError::BadRequest(format!(
            "theme '{}' fails WCAG AA contrast (>= 4.5:1) between palette.text and palette.surface",
            manifest.theme_id
        )));
    }

    let ty = &manifest.typography;
    validate_css_token_value("typography.heading_font", &ty.heading_font)?;
    validate_css_token_value("typography.body_font", &ty.body_font)?;
    validate_css_token_value("typography.mono_font", &ty.mono_font)?;
    check_allowed(
        "typography.font_preset",
        &ty.font_preset,
        ALLOWED_FONT_PRESETS,
    )?;
    if !(12..=24).contains(&ty.base_size_px) {
        return Err(FabricError::BadRequest(
            "typography.base_size_px must be between 12 and 24".to_string(),
        ));
    }

    let v = &manifest.visual;
    check_allowed("visual.layout_mode", &v.layout_mode, ALLOWED_LAYOUT_MODES)?;
    check_allowed(
        "visual.header_style",
        &v.header_style,
        ALLOWED_HEADER_STYLES,
    )?;
    check_allowed(
        "visual.footer_style",
        &v.footer_style,
        ALLOWED_FOOTER_STYLES,
    )?;
    check_allowed("visual.hero_style", &v.hero_style, ALLOWED_HERO_STYLES)?;
    check_allowed("visual.density", &v.density, ALLOWED_DENSITIES)?;
    check_allowed(
        "visual.radius_preset",
        &v.radius_preset,
        ALLOWED_RADIUS_PRESETS,
    )?;
    check_allowed(
        "visual.shadow_style",
        &v.shadow_style,
        ALLOWED_SHADOW_STYLES,
    )?;
    if !(320..v.tablet_bp_px).contains(&v.mobile_bp_px)
        || v.tablet_bp_px >= v.desktop_bp_px
        || v.desktop_bp_px > 2560
    {
        return Err(FabricError::BadRequest(
            "responsive breakpoints must satisfy 320 <= mobile < tablet < desktop <= 2560"
                .to_string(),
        ));
    }
    if manifest.templates.is_empty() {
        return Err(FabricError::BadRequest(
            "theme must include at least one page template".to_string(),
        ));
    }
    if manifest.components.is_empty() {
        return Err(FabricError::BadRequest(
            "theme must declare at least one reusable component".to_string(),
        ));
    }
    for field in &manifest.overridable_fields {
        if !ALL_OVERRIDABLE_FIELDS.contains(&field.as_str()) {
            return Err(FabricError::BadRequest(format!(
                "unsupported overridable_field '{field}'"
            )));
        }
    }
    Ok(())
}

pub fn validate_theme_overrides(
    overrides: &ThemeUserOverrides,
    manifest: &ThemeManifest,
) -> Result<(), FabricError> {
    let allow = |name: &str| -> Result<(), FabricError> {
        if manifest.overridable_fields.iter().any(|f| f == name) {
            Ok(())
        } else {
            Err(FabricError::BadRequest(format!(
                "theme '{}' does not allow overriding '{}'",
                manifest.theme_id, name
            )))
        }
    };

    if let Some(ref title) = overrides.site_title {
        allow("site_title")?;
        validate_css_token_value("overrides.site_title", title)?;
    }
    if let Some(ref sub) = overrides.subtitle {
        allow("subtitle")?;
        validate_css_token_value("overrides.subtitle", sub)?;
    }
    for (field, opt) in [
        ("accent", &overrides.accent),
        ("accent_secondary", &overrides.accent_secondary),
        ("accent_solid", &overrides.accent_solid),
        ("bg", &overrides.bg),
        ("surface", &overrides.surface),
        ("text", &overrides.text),
        ("muted", &overrides.muted),
    ] {
        if let Some(hex) = opt {
            allow(field)?;
            let _ = validate_hex_color(field, hex)?;
        }
    }
    if let Some(ref v) = overrides.surface_mode {
        allow("surface_mode")?;
        check_allowed("overrides.surface_mode", v, ALLOWED_SURFACE_MODES)?;
    }
    if let Some(ref v) = overrides.accent_key {
        allow("accent_key")?;
        check_allowed("overrides.accent_key", v, ALLOWED_ACCENT_KEYS)?;
    }
    if let Some(ref v) = overrides.font_preset {
        allow("font_preset")?;
        check_allowed("overrides.font_preset", v, ALLOWED_FONT_PRESETS)?;
    }
    if let Some(ref v) = overrides.radius_preset {
        allow("radius_preset")?;
        check_allowed("overrides.radius_preset", v, ALLOWED_RADIUS_PRESETS)?;
    }
    if let Some(ref v) = overrides.layout_mode {
        allow("layout_mode")?;
        check_allowed("overrides.layout_mode", v, ALLOWED_LAYOUT_MODES)?;
    }
    if let Some(ref v) = overrides.header_style {
        allow("header_style")?;
        check_allowed("overrides.header_style", v, ALLOWED_HEADER_STYLES)?;
    }
    if let Some(ref v) = overrides.footer_style {
        allow("footer_style")?;
        check_allowed("overrides.footer_style", v, ALLOWED_FOOTER_STYLES)?;
    }
    if let Some(ref v) = overrides.density {
        allow("density")?;
        check_allowed("overrides.density", v, ALLOWED_DENSITIES)?;
    }
    if let Some(ref loc) = overrides.default_locale {
        allow("default_locale")?;
        validate_css_token_value("overrides.default_locale", loc)?;
    }
    if let Some(ref list) = overrides.enabled_locales {
        allow("enabled_locales")?;
        for loc in list {
            validate_css_token_value("overrides.enabled_locales", loc)?;
        }
    }
    Ok(())
}

/// Migrates legacy schema v0 / `MICRO_THEME`-shaped documents to canonical v1 `ThemeManifest`,
/// rejecting incompatible future major schemas (`schema_version > 1`).
pub fn migrate_theme_json(
    raw: serde_json::Value,
) -> Result<(ThemeManifest, ThemeCompatibilityStatus), FabricError> {
    let schema_ver = raw
        .get("schema_version")
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as u32;
    if schema_ver > THEME_SCHEMA_VERSION_CURRENT {
        return Err(FabricError::BadRequest(format!(
            "theme schema_version {schema_ver} is incompatible with engine schema {THEME_SCHEMA_VERSION_CURRENT}"
        )));
    }
    if schema_ver == THEME_SCHEMA_VERSION_CURRENT {
        let manifest: ThemeManifest = serde_json::from_value(raw)
            .map_err(|e| FabricError::BadRequest(format!("invalid theme manifest v1 JSON: {e}")))?;
        validate_theme_manifest(&manifest)?;
        return Ok((manifest, ThemeCompatibilityStatus::Compatible));
    }

    let theme_id = raw
        .get("theme_id")
        .or_else(|| raw.get("id"))
        .and_then(|v| v.as_str())
        .unwrap_or("migrated-theme")
        .to_string();
    let name = raw
        .get("name")
        .or_else(|| raw.get("siteTitle"))
        .and_then(|v| v.as_str())
        .unwrap_or("Migrated Legacy Theme")
        .to_string();
    let surface_mode = raw
        .get("surface")
        .and_then(|v| v.as_str())
        .filter(|s| ALLOWED_SURFACE_MODES.contains(s))
        .unwrap_or("light");
    let accent_key = raw
        .get("accentClass")
        .or_else(|| raw.get("accent_key"))
        .and_then(|v| v.as_str())
        .filter(|s| ALLOWED_ACCENT_KEYS.contains(s))
        .unwrap_or("indigo");
    let font_preset = raw
        .get("font")
        .and_then(|v| v.as_str())
        .filter(|s| ALLOWED_FONT_PRESETS.contains(s))
        .unwrap_or("sans");
    let layout_mode = raw
        .get("layout")
        .and_then(|v| v.as_str())
        .filter(|s| ALLOWED_LAYOUT_MODES.contains(s))
        .unwrap_or("showcase");

    let mut palette = match surface_mode {
        "paper" => ThemeColorPalette {
            bg: "#fbf9f5".to_string(),
            surface: "#ffffff".to_string(),
            surface_2: "rgba(251,249,245,0.92)".to_string(),
            border: "rgba(120,113,108,0.18)".to_string(),
            text: "#1c1917".to_string(),
            muted: "#57534e".to_string(),
            hero_title_start: "#1c1917".to_string(),
            hero_title_end: "#44403c".to_string(),
            surface_mode: "paper".to_string(),
            ..ThemeColorPalette::default()
        },
        "light" => ThemeColorPalette {
            bg: "#f8fafc".to_string(),
            surface: "#ffffff".to_string(),
            surface_2: "rgba(241,245,249,0.9)".to_string(),
            border: "rgba(15,23,42,0.12)".to_string(),
            text: "#0f172a".to_string(),
            muted: "#475569".to_string(),
            hero_title_start: "#0f172a".to_string(),
            hero_title_end: "#334155".to_string(),
            surface_mode: "light".to_string(),
            ..ThemeColorPalette::default()
        },
        _ => ThemeColorPalette::default(),
    };
    palette.accent_key = accent_key.to_string();

    let mut typography = ThemeTypography {
        font_preset: font_preset.to_string(),
        ..ThemeTypography::default()
    };
    if font_preset == "serif" {
        typography.heading_font = "Georgia, Cambria, \"Times New Roman\", serif".to_string();
        typography.body_font = "Georgia, Cambria, \"Times New Roman\", serif".to_string();
    }
    let visual = ThemeVisualTokens {
        layout_mode: layout_mode.to_string(),
        ..ThemeVisualTokens::default()
    };
    let now = Utc::now();
    let manifest = ThemeManifest {
        theme_id,
        name,
        tagline: "Migrated from schema v0".to_string(),
        description: "Automatically upgraded from legacy MICRO_THEME config to schema v1."
            .to_string(),
        category: ThemeCategory::SmallBusiness,
        schema_version: THEME_SCHEMA_VERSION_CURRENT,
        version: "1.0.0".to_string(),
        min_engine_version: ENGINE_COMPAT_VERSION.to_string(),
        author: "HEAV3NS Migration".to_string(),
        is_builtin: false,
        owner_tenant_id: None,
        tags: vec!["migrated".to_string()],
        style_traits: vec![surface_mode.to_string(), layout_mode.to_string()],
        marketplace: crate::domain::cms::themes::manifest::ThemeMarketplaceMeta {
            genre: "legacy_migrated".to_string(),
            contrast_ratio_milli: wcag_contrast_ratio_milli(&palette.text, &palette.bg)
                .unwrap_or(7000),
            ..Default::default()
        },
        palette,
        typography,
        visual,
        templates: vec![ThemePageTemplate {
            template_id: "home-migrated".to_string(),
            slug: "home".to_string(),
            title: "Home".to_string(),
            badge: "Overview".to_string(),
            summary: "Migrated default overview page".to_string(),
            body: vec!["Migrated site content.".to_string()],
            sections: vec![],
            nav_placement: Some("header".to_string()),
            nav_group: Some("Primary".to_string()),
        }],
        components: vec![ThemeComponentSpec {
            component_id: "comp-cta".to_string(),
            kind: "cta".to_string(),
            label: "Call to Action".to_string(),
            description: "Primary CTA banner".to_string(),
            default_props: serde_json::json!({
                "id": "cta_default",
                "type": "cta",
                "heading": "Get Started",
                "subtext": "Launch your microsite",
                "buttonLabel": "Explore"
            }),
        }],
        overridable_fields: ALL_OVERRIDABLE_FIELDS
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
        created_at: now,
        updated_at: now,
    };
    validate_theme_manifest(&manifest)?;
    Ok((manifest, ThemeCompatibilityStatus::AutoMigrated))
}
