// [LAYER: DOMAIN]
//! Curated builtin themes 1-4: Personal Portfolio, Small Business, Professional Services,
//! and Creative Studio (0% I/O).

use chrono::{TimeZone, Utc};

use crate::domain::cms::themes::manifest::{
    ThemeManifest, ThemeMarketplaceMeta, ENGINE_COMPAT_VERSION, THEME_SCHEMA_VERSION_CURRENT,
};
use crate::domain::cms::themes::templates::{ThemeCategory, ThemeComponentSpec, ThemePageTemplate};
use crate::domain::cms::themes::tokens::{ThemeColorPalette, ThemeTypography, ThemeVisualTokens};
use crate::domain::cms::themes::validation::ALL_OVERRIDABLE_FIELDS;

pub(super) fn meta(
    genre: &str,
    professions: &[&str],
    industry_verticals: &[&str],
    collection_badges: &[&str],
    use_cases: &[&str],
) -> ThemeMarketplaceMeta {
    ThemeMarketplaceMeta {
        genre: genre.to_string(),
        professions: professions.iter().map(|s| (*s).to_string()).collect(),
        industry_verticals: industry_verticals
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
        collection_badges: collection_badges.iter().map(|s| (*s).to_string()).collect(),
        use_cases: use_cases.iter().map(|s| (*s).to_string()).collect(),
        featured_highlights: Vec::new(),
        ideal_team_size: String::new(),
        release_notes: String::new(),
        contrast_ratio_milli: 0,
    }
}

pub(super) fn overridable_all() -> Vec<String> {
    ALL_OVERRIDABLE_FIELDS
        .iter()
        .map(|s| (*s).to_string())
        .collect()
}

pub(super) fn comp(
    id: &str,
    kind: &str,
    label: &str,
    desc: &str,
    props: serde_json::Value,
) -> ThemeComponentSpec {
    ThemeComponentSpec {
        component_id: id.to_string(),
        kind: kind.to_string(),
        label: label.to_string(),
        description: desc.to_string(),
        default_props: props,
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn tpl(
    id: &str,
    slug: &str,
    title: &str,
    badge: &str,
    summary: &str,
    body: Vec<&str>,
    sections: Vec<serde_json::Value>,
    nav_placement: Option<&str>,
    nav_group: Option<&str>,
) -> ThemePageTemplate {
    ThemePageTemplate {
        template_id: id.to_string(),
        slug: slug.to_string(),
        title: title.to_string(),
        badge: badge.to_string(),
        summary: summary.to_string(),
        body: body.into_iter().map(str::to_string).collect(),
        sections,
        nav_placement: nav_placement.map(str::to_string),
        nav_group: nav_group.map(str::to_string),
    }
}

pub(crate) fn builtin_themes_part_a() -> Vec<ThemeManifest> {
    let ts = Utc
        .with_ymd_and_hms(2026, 11, 1, 0, 0, 0)
        .single()
        .unwrap_or_else(Utc::now);

    vec![
        // 1. Personal Website & Portfolio
        ThemeManifest {
            theme_id: "atelier-folio".to_string(),
            name: "Atelier Folio".to_string(),
            tagline: "Split architectural hero, serif headings, and warm archival paper".to_string(),
            description: "Crafted for independent designers, researchers, writers, and engineers presenting curated case studies, biography milestones, and direct links.".to_string(),
            category: ThemeCategory::PersonalPortfolio,
            schema_version: THEME_SCHEMA_VERSION_CURRENT,
            version: "1.1.0".to_string(),
            min_engine_version: ENGINE_COMPAT_VERSION.to_string(),
            author: "HEAV3NS Design System".to_string(),
            is_builtin: true,
            owner_tenant_id: None,
            tags: vec!["portfolio".into(), "minimal".into(), "archival".into(), "writer".into()],
            style_traits: vec!["warm".into(), "serif".into(), "editorial".into(), "hairline".into()],
            marketplace: meta(
                "architectural_portfolio",
                &["UX/Product Designer", "Systems Engineer", "Technical Writer", "Researcher"],
                &["Design & Engineering", "Independent Consulting"],
                &["staff_picks", "portfolios_creators_studios"],
                &["Design Case Studies", "Biography & CV", "Advisory Inquiries"],
            ),
            palette: ThemeColorPalette {
                bg: "#faf7f2".into(),
                surface: "#ffffff".into(),
                surface_2: "rgba(250,247,242,0.92)".into(),
                border: "rgba(41,37,36,0.16)".into(),
                text: "#1c1917".into(),
                muted: "#57534e".into(),
                accent: "#4f46e5".into(),
                accent_secondary: "#b45309".into(),
                accent_solid: "#3730a3".into(),
                hero_title_start: "#1c1917".into(),
                hero_title_end: "#44403c".into(),
                alt_bg: "#0f1115".into(),
                alt_surface: "#171a21".into(),
                alt_surface_2: "rgba(23,26,33,0.9)".into(),
                alt_border: "rgba(214,211,209,0.18)".into(),
                alt_text: "#f5f5f4".into(),
                alt_muted: "#a8a29e".into(),
                surface_mode: "paper".into(),
                accent_key: "indigo".into(),
            },
            typography: ThemeTypography {
                heading_font: "Georgia, Cambria, \"Times New Roman\", serif".into(),
                body_font: "ui-sans-serif, -apple-system, BlinkMacSystemFont, \"Segoe UI\", sans-serif".into(),
                mono_font: "ui-monospace, SFMono-Regular, Menlo, monospace".into(),
                font_preset: "serif".into(),
                base_size_px: 16,
                scale_ratio_milli: 1333,
                heading_weight: 600,
                line_height_milli: 1680,
            },
            visual: ThemeVisualTokens {
                layout_mode: "split_hero".into(),
                header_style: "minimal_border".into(),
                footer_style: "minimal".into(),
                hero_style: "split_asymmetric".into(),
                density: "airy".into(),
                radius_preset: "sharp".into(),
                radius_card_px: 4,
                radius_hero_px: 6,
                radius_button_px: 4,
                border_width_px: 1,
                shadow_style: "none".into(),
                max_width_px: 1020,
                grid_min_col_px: 300,
                mobile_bp_px: 520,
                tablet_bp_px: 780,
                desktop_bp_px: 1120,
                aspect_ratio_hero: "4 / 3".into(),
                aspect_ratio_card: "3 / 2".into(),
            },
            templates: vec![
                tpl(
                    "af-home", "home", "Selected Works & Practice", "Portfolio",
                    "Independent systems design, writing, and digital architecture.",
                    vec!["Crafting calm software, legible interfaces, and enduring research artifacts."],
                    vec![
                        serde_json::json!({"id":"af_split","type":"feature_split","heading":"Focus Areas","eyebrow":"Practice","title":"Human-Scale Interfaces","description":"End-to-end design engineering from protocol modeling to responsive static rendering.","bullets":["Design Systems & Tokens","Full-Stack Architecture","Editorial Publishing"]}),
                        serde_json::json!({"id":"af_gal","type":"gallery","heading":"Recent Case Studies","items":[{"title":"Monolith Atlas","caption":"Cartographic reader • 2026","aspect":"16:10"},{"title":"Lumen Type Foundry","caption":"Specimen showcase • 2025","aspect":"16:10"}]})
                    ],
                    Some("header"), Some("Portfolio"),
                ),
                tpl(
                    "af-about", "about", "Biography & Milestones", "Profile",
                    "Background, speaking, and selected career notes.",
                    vec!["Ten years partnering with founders, research labs, and cultural institutions."],
                    vec![serde_json::json!({"id":"af_tl","type":"timeline","heading":"Timeline","items":[{"phase":"2026","title":"Principal Design Engineer","description":"Leading modular publishing infrastructure."},{"phase":"2023","title":"Founding Studio Partner","description":"Shipped 14 editorial and product sites."}]})],
                    Some("header"), Some("Profile"),
                ),
                tpl(
                    "af-contact", "contact", "Correspondence & Links", "Contact",
                    "Available for advisory engagements and select collaborations.",
                    vec!["Reach out directly via the interactive studio channel or verified social handles."],
                    vec![serde_json::json!({"id":"af_links","type":"links","heading":"Verified Channels","items":[{"id":"web","platform":"website","label":"Studio Archive","href":"https://example.org"}]})],
                    Some("footer"), Some("Profile"),
                ),
            ],
            components: vec![
                comp("af-feature-split", "feature_split", "Spotlight Split", "Asymmetric practice highlight", serde_json::json!({"id":"fs","type":"feature_split","heading":"Practice","eyebrow":"Craft","title":"Systems","description":"Structured clarity","bullets":["Fast","Accessible"]})),
                comp("af-gallery", "gallery", "Case Study Gallery", "Aspect-locked project plates", serde_json::json!({"id":"gal","type":"gallery","heading":"Projects","items":[{"title":"Work 01","caption":"2026","aspect":"4:3"}]})),
                comp("af-timeline", "timeline", "Career Timeline", "Chronological milestone list", serde_json::json!({"id":"tl","type":"timeline","heading":"Milestones","items":[{"phase":"2026","title":"Current Role","description":"Independent work"}]})),
            ],
            overridable_fields: overridable_all(),
            created_at: ts,
            updated_at: ts,
        },
        // 2. Small Business Website
        ThemeManifest {
            theme_id: "harbor-craft".to_string(),
            name: "Harbor Craft".to_string(),
            tagline: "Warm neighborhood storefront with emerald trust cues and service cards".to_string(),
            description: "Built for local studios, workshops, cafes, clinics, and independent businesses needing clear hours, customer reviews, service menus, and direct inquiries.".to_string(),
            category: ThemeCategory::SmallBusiness,
            schema_version: THEME_SCHEMA_VERSION_CURRENT,
            version: "1.0.0".to_string(),
            min_engine_version: ENGINE_COMPAT_VERSION.to_string(),
            author: "HEAV3NS Design System".to_string(),
            is_builtin: true,
            owner_tenant_id: None,
            tags: vec!["local".into(), "business".into(), "hospitality".into(), "services".into()],
            style_traits: vec!["welcoming".into(), "rounded".into(), "emerald".into(), "light".into()],
            marketplace: meta(
                "local_business_services",
                &["Local Workshop", "Home Services", "Neighborhood Cafe", "Dental Clinic"],
                &["Local Business", "Home & Trade Services"],
                &["staff_picks", "hospitality_clinics_firms"],
                &["Service Menu", "Customer Reviews", "Hours & Booking"],
            ),
            palette: ThemeColorPalette {
                bg: "#f6f8f7".into(),
                surface: "#ffffff".into(),
                surface_2: "rgba(255,255,255,0.9)".into(),
                border: "rgba(6,78,59,0.14)".into(),
                text: "#0f241d".into(),
                muted: "#425950".into(),
                accent: "#047857".into(),
                accent_secondary: "#b45309".into(),
                accent_solid: "#065f46".into(),
                hero_title_start: "#0f241d".into(),
                hero_title_end: "#047857".into(),
                alt_bg: "#091713".into(),
                alt_surface: "#10241e".into(),
                alt_surface_2: "rgba(16,36,30,0.88)".into(),
                alt_border: "rgba(167,243,208,0.18)".into(),
                alt_text: "#ecfdf5".into(),
                alt_muted: "#a7f3d0".into(),
                surface_mode: "light".into(),
                accent_key: "emerald".into(),
            },
            typography: ThemeTypography {
                heading_font: "ui-sans-serif, -apple-system, BlinkMacSystemFont, \"Segoe UI\", sans-serif".into(),
                body_font: "ui-sans-serif, -apple-system, BlinkMacSystemFont, \"Segoe UI\", sans-serif".into(),
                mono_font: "ui-monospace, SFMono-Regular, Menlo, monospace".into(),
                font_preset: "sans".into(),
                base_size_px: 16,
                scale_ratio_milli: 1220,
                heading_weight: 700,
                line_height_milli: 1620,
            },
            visual: ThemeVisualTokens {
                layout_mode: "showcase".into(),
                header_style: "sticky_glass".into(),
                footer_style: "columns".into(),
                hero_style: "card_elevated".into(),
                density: "comfortable".into(),
                radius_preset: "rounded".into(),
                radius_card_px: 16,
                radius_hero_px: 20,
                radius_button_px: 12,
                border_width_px: 1,
                shadow_style: "soft".into(),
                max_width_px: 1080,
                grid_min_col_px: 290,
                mobile_bp_px: 520,
                tablet_bp_px: 780,
                desktop_bp_px: 1120,
                aspect_ratio_hero: "16 / 9".into(),
                aspect_ratio_card: "4 / 3".into(),
            },
            templates: vec![
                tpl(
                    "hc-home", "home", "Welcome to Our Workshop", "Local Studio",
                    "Crafted neighborhood services, transparent pricing, and same-week booking.",
                    vec!["Serving our community with dependable workmanship, honest estimates, and friendly support."],
                    vec![
                        serde_json::json!({"id":"hc_cards","type":"cards","heading":"Signature Services","items":[{"title":"Initial Consultation","tag":"Complimentary","description":"On-site review and written scope within 24 hours."},{"title":"Seasonal Maintenance","tag":"Popular","description":"Scheduled preventative care and inspection."},{"title":"Custom Restoration","tag":"Bespoke","description":"Tailored craft work built to last."}]}),
                        serde_json::json!({"id":"hc_test","type":"testimonials","heading":"Neighbor Reviews","items":[{"quote":"Prompt, spotless, and transparent pricing from start to finish.","author":"Elena R.","role":"Homeowner"}]})
                    ],
                    Some("header"), Some("Business"),
                ),
                tpl(
                    "hc-faq", "faq", "Hours, Booking & FAQ", "Info",
                    "Everything new visitors ask before stopping by.",
                    vec!["Open Tuesday through Saturday, 8:30 AM – 6:00 PM."],
                    vec![serde_json::json!({"id":"hc_faq","type":"faq","heading":"Common Questions","items":[{"question":"Do I need an appointment?","answer":"Walk-ins are welcome; reservations guarantee immediate attention."}]})],
                    Some("header"), Some("Business"),
                ),
                tpl(
                    "hc-contact", "contact", "Visit & Book", "Contact",
                    "Send us a message or request an estimate.",
                    vec!["Replies within one business day."],
                    vec![serde_json::json!({"id":"hc_cta","type":"cta","heading":"Schedule a Visit","subtext":"Tell us what you need and our team will follow up.","buttonLabel":"Request Booking"})],
                    Some("footer"), Some("Support"),
                ),
            ],
            components: vec![
                comp("hc-services", "cards", "Service Menu", "Structured offerings with pricing tags", serde_json::json!({"id":"srv","type":"cards","heading":"Services","items":[{"title":"Service","tag":"$95","description":"Includes inspection"}]})),
                comp("hc-testimonials", "testimonials", "Customer Reviews", "Verified local client quotes", serde_json::json!({"id":"rev","type":"testimonials","heading":"Reviews","items":[{"quote":"Great experience.","author":"Client","role":"Local"}]})),
            ],
            overridable_fields: overridable_all(),
            created_at: ts,
            updated_at: ts,
        },
        // 3. Professional Services
        ThemeManifest {
            theme_id: "lexicon-counsel".to_string(),
            name: "Lexicon Counsel".to_string(),
            tagline: "Structured outline sidebar, crisp slate surface, and authoritative typography".to_string(),
            description: "Engineered for consultancies, legal practices, accounting firms, and technical advisories where clarity, credentials, practice areas, and transparent retainers matter.".to_string(),
            category: ThemeCategory::ProfessionalServices,
            schema_version: THEME_SCHEMA_VERSION_CURRENT,
            version: "1.0.0".to_string(),
            min_engine_version: ENGINE_COMPAT_VERSION.to_string(),
            author: "HEAV3NS Design System".to_string(),
            is_builtin: true,
            owner_tenant_id: None,
            tags: vec!["consulting".into(), "advisory".into(), "legal".into(), "documentation".into()],
            style_traits: vec!["structured".into(), "authoritative".into(), "sidebar".into(), "compact".into()],
            marketplace: meta(
                "legal_advisory",
                &["Law Firm", "Management Consulting", "Accounting Practice", "Compliance Advisory"],
                &["Legal & Compliance", "Professional Advisory"],
                &["hospitality_clinics_firms", "docs_events_academies"],
                &["Practice Areas", "Engagement Retainers", "Client Intake"],
            ),
            palette: ThemeColorPalette {
                bg: "#f8fafc".into(),
                surface: "#ffffff".into(),
                surface_2: "rgba(241,245,249,0.92)".into(),
                border: "rgba(15,23,42,0.14)".into(),
                text: "#0f172a".into(),
                muted: "#475569".into(),
                accent: "#1d4ed8".into(),
                accent_secondary: "#334155".into(),
                accent_solid: "#1e3a8a".into(),
                hero_title_start: "#0f172a".into(),
                hero_title_end: "#1e3a8a".into(),
                alt_bg: "#0b1120".into(),
                alt_surface: "#111827".into(),
                alt_surface_2: "rgba(17,24,39,0.9)".into(),
                alt_border: "rgba(148,163,184,0.2)".into(),
                alt_text: "#f8fafc".into(),
                alt_muted: "#94a3b8".into(),
                surface_mode: "light".into(),
                accent_key: "indigo".into(),
            },
            typography: ThemeTypography {
                heading_font: "Georgia, Cambria, \"Times New Roman\", serif".into(),
                body_font: "ui-sans-serif, -apple-system, BlinkMacSystemFont, \"Segoe UI\", sans-serif".into(),
                mono_font: "ui-monospace, SFMono-Regular, Menlo, monospace".into(),
                font_preset: "sans".into(),
                base_size_px: 15,
                scale_ratio_milli: 1200,
                heading_weight: 700,
                line_height_milli: 1550,
            },
            visual: ThemeVisualTokens {
                layout_mode: "docs".into(),
                header_style: "sticky_glass".into(),
                footer_style: "columns".into(),
                hero_style: "card_elevated".into(),
                density: "compact".into(),
                radius_preset: "sharp".into(),
                radius_card_px: 6,
                radius_hero_px: 8,
                radius_button_px: 6,
                border_width_px: 1,
                shadow_style: "soft".into(),
                max_width_px: 1140,
                grid_min_col_px: 280,
                mobile_bp_px: 520,
                tablet_bp_px: 780,
                desktop_bp_px: 1120,
                aspect_ratio_hero: "21 / 9".into(),
                aspect_ratio_card: "16 / 9".into(),
            },
            templates: vec![
                tpl(
                    "lc-home", "home", "Practice Overview & Standards", "Advisory",
                    "Evidence-based counsel, regulatory readiness, and executive strategy.",
                    vec!["Partnering with leadership teams on governance, architecture, and risk mitigation."],
                    vec![
                        serde_json::json!({"id":"lc_stats","type":"stats","heading":"Track Record","items":[{"label":"Client Audits","value":"180+"},{"label":"Response SLA","value":"< 4h"},{"label":"Retention","value":"96%"}]}),
                        serde_json::json!({"id":"lc_tiers","type":"pricing_tiers","heading":"Engagement Models","items":[{"name":"Diagnostic Sprint","price":"$2,400","period":"fixed","badge":"2 Weeks","features":["Architecture Audit","Executive Briefing"],"ctaLabel":"Book Sprint"},{"name":"Retained Counsel","price":"$4,800","period":"/ month","badge":"Ongoing","features":["Weekly Review","Priority Advisory"],"ctaLabel":"Inquire"}]})
                    ],
                    Some("header"), Some("Practice"),
                ),
                tpl(
                    "lc-methodology", "methodology", "Engagement Methodology", "Process",
                    "Structured four-phase discovery, analysis, remediation, and sign-off.",
                    vec!["Every engagement produces written findings, measurable controls, and clear accountability."],
                    vec![serde_json::json!({"id":"lc_tl","type":"timeline","heading":"Delivery Phases","items":[{"phase":"Phase 01","title":"Discovery & Scoping","description":"Stakeholder interviews and baseline telemetry."},{"phase":"Phase 02","title":"Remediation Blueprint","description":"Prioritized roadmap with acceptance gates."}]})],
                    Some("header"), Some("Practice"),
                ),
                tpl(
                    "lc-contact", "contact", "Schedule a Consultation", "Intake",
                    "Confidential initial briefing with a senior partner.",
                    vec!["Submit your inquiry through our encrypted client portal or contact desk."],
                    vec![],
                    Some("footer"), Some("Firm"),
                ),
            ],
            components: vec![
                comp("lc-pricing", "pricing_tiers", "Engagement Retainers", "Structured advisory tier cards", serde_json::json!({"id":"pt","type":"pricing_tiers","heading":"Retainers","items":[{"name":"Advisory","price":"$3,000","period":"/ mo","badge":"Core","features":["Monthly brief"],"ctaLabel":"Select"}]})),
                comp("lc-stats", "stats", "Firm Credentials", "Key practice KPI strip", serde_json::json!({"id":"st","type":"stats","heading":"Credentials","items":[{"label":"Years","value":"12+"}]})),
            ],
            overridable_fields: overridable_all(),
            created_at: ts,
            updated_at: ts,
        },
        // 4. Creative Studio & Independent Artists
        ThemeManifest {
            theme_id: "kinetic-monolith".to_string(),
            name: "Kinetic Monolith".to_string(),
            tagline: "Obsidian bento grid, bold masthead bar, crisp offsets, and crimson accents".to_string(),
            description: "High-contrast dark visual identity for creative agencies, musicians, directors, and digital artists showcasing exhibition galleries and bold typography.".to_string(),
            category: ThemeCategory::CreativeStudio,
            schema_version: THEME_SCHEMA_VERSION_CURRENT,
            version: "1.0.0".to_string(),
            min_engine_version: ENGINE_COMPAT_VERSION.to_string(),
            author: "HEAV3NS Design System".to_string(),
            is_builtin: true,
            owner_tenant_id: None,
            tags: vec!["creative".into(), "dark".into(), "bento".into(), "artist".into()],
            style_traits: vec!["bold".into(), "obsidian".into(), "brutalist".into(), "gallery".into()],
            marketplace: meta(
                "creative_studio_showcase",
                &["Creative Director", "Digital Artist", "Record Label", "Brand Studio"],
                &["Creative Agency", "Arts & Entertainment"],
                &["portfolios_creators_studios"],
                &["Exhibition Bento", "Artist Bio Links", "Client Commissions"],
            ),
            palette: ThemeColorPalette {
                bg: "#09090b".into(),
                surface: "#121217".into(),
                surface_2: "rgba(18,18,23,0.92)".into(),
                border: "rgba(244,63,94,0.34)".into(),
                text: "#fafafa".into(),
                muted: "#a1a1aa".into(),
                accent: "#fb7185".into(),
                accent_secondary: "#a78bfa".into(),
                accent_solid: "#be123c".into(),
                hero_title_start: "#ffffff".into(),
                hero_title_end: "#fda4af".into(),
                alt_bg: "#fafaf9".into(),
                alt_surface: "#ffffff".into(),
                alt_surface_2: "rgba(255,255,255,0.94)".into(),
                alt_border: "rgba(24,24,27,0.22)".into(),
                alt_text: "#09090b".into(),
                alt_muted: "#52525b".into(),
                surface_mode: "dark".into(),
                accent_key: "rose".into(),
            },
            typography: ThemeTypography {
                heading_font: "ui-sans-serif, -apple-system, BlinkMacSystemFont, \"Segoe UI\", sans-serif".into(),
                body_font: "ui-sans-serif, -apple-system, BlinkMacSystemFont, \"Segoe UI\", sans-serif".into(),
                mono_font: "ui-monospace, SFMono-Regular, Menlo, Monaco, monospace".into(),
                font_preset: "mono".into(),
                base_size_px: 16,
                scale_ratio_milli: 1380,
                heading_weight: 800,
                line_height_milli: 1560,
            },
            visual: ThemeVisualTokens {
                layout_mode: "studio_bento".into(),
                header_style: "bold_bar".into(),
                footer_style: "editorial_colophon".into(),
                hero_style: "aurora_spotlight".into(),
                density: "comfortable".into(),
                radius_preset: "sharp".into(),
                radius_card_px: 8,
                radius_hero_px: 10,
                radius_button_px: 4,
                border_width_px: 2,
                shadow_style: "crisp_offset".into(),
                max_width_px: 1180,
                grid_min_col_px: 310,
                mobile_bp_px: 520,
                tablet_bp_px: 780,
                desktop_bp_px: 1160,
                aspect_ratio_hero: "16 / 9".into(),
                aspect_ratio_card: "1 / 1".into(),
            },
            templates: vec![
                tpl(
                    "km-home", "home", "Kinetic Studio & Exhibitions", "Studio 2026",
                    "Direction, motion systems, sound design, and experimental web works.",
                    vec!["We build tactile digital experiences for cultural launches and forward-looking brands."],
                    vec![
                        serde_json::json!({"id":"km_gal","type":"gallery","heading":"Featured Plates","items":[{"title":"NOCTURNE IV","caption":"Stage visuals & projection","aspect":"1:1"},{"title":"SYNTHETIC FLORA","caption":"Generative print edition","aspect":"1:1"},{"title":"SIGNAL PRESS","caption":"Interactive exhibition","aspect":"16:9"}]}),
                        serde_json::json!({"id":"km_cta","type":"cta","heading":"Commission a Project","subtext":"Booking Q1/Q2 creative direction & custom builds.","buttonLabel":"Open Studio Brief"})
                    ],
                    Some("header"), Some("Studio"),
                ),
                tpl(
                    "km-bio", "bio", "Releases & Links", "Channels",
                    "Exhibitions, recordings, and verified studio links.",
                    vec!["Direct links to current works and press kits."],
                    vec![serde_json::json!({"id":"km_links","type":"links","heading":"Studio Links","items":[{"id":"ig","platform":"instagram","label":"Visual Archive","href":"https://example.org"}]})],
                    Some("header"), Some("Studio"),
                ),
            ],
            components: vec![
                comp("km-gallery", "gallery", "Exhibition Bento", "Square & widescreen plates", serde_json::json!({"id":"kg","type":"gallery","heading":"Plates","items":[{"title":"Series A","caption":"2026","aspect":"1:1"}]})),
                comp("km-links", "links", "Artist Links", "Direct channel cards", serde_json::json!({"id":"kl","type":"links","heading":"Channels","items":[]})),
            ],
            overridable_fields: overridable_all(),
            created_at: ts,
            updated_at: ts,
        },
    ]
}

pub(crate) fn enrich_builtin_theme_meta(theme: &mut ThemeManifest) {
    let mp = &mut theme.marketplace;
    if mp.ideal_team_size.is_empty() {
        mp.ideal_team_size = match theme.category {
            ThemeCategory::PersonalPortfolio => {
                "Solo Creators & Independent Principals".to_string()
            }
            ThemeCategory::SmallBusiness => "Local Teams (1–25 Staff)".to_string(),
            ThemeCategory::ProfessionalServices => {
                "Practices & Boutiques (2–80 Advisors)".to_string()
            }
            ThemeCategory::CreativeStudio => "Studios & Collectives (2–30 Makers)".to_string(),
            ThemeCategory::ProductLanding => "Startups & Product Teams (3–150)".to_string(),
            ThemeCategory::EditorialPublishing => "Writers, Editors & Newsrooms (1–40)".to_string(),
            ThemeCategory::CommunityOrg => "Nonprofits, Labs & Guilds (5–500 Members)".to_string(),
            ThemeCategory::IndependentStorefront => {
                "Makers & D2C Merchants (1–35 Staff)".to_string()
            }
        };
    }

    if mp.featured_highlights.is_empty() {
        let ratio = (mp.contrast_ratio_milli as f64) / 1000.0;
        let page_count = theme.templates.len();
        let comp_count = theme.components.len();
        let mut highlights = vec![
            format!(
                "{page_count} starter pages & {comp_count} modular section blueprints ready to publish"
            ),
            format!(
                "WCAG verified {ratio:.1}:1 foreground contrast on {} surface",
                theme.palette.surface_mode
            ),
            format!(
                "{} layout with {} header & {} radius system",
                theme.visual.layout_mode.replace('_', " "),
                theme.visual.header_style.replace('_', " "),
                theme.visual.radius_preset
            ),
        ];
        if let Some(first_prof) = mp.professions.first() {
            highlights.push(format!("Tuned specifically for {first_prof} workflows"));
        }
        mp.featured_highlights = highlights;
    }

    if mp.release_notes.is_empty() {
        mp.release_notes = format!(
            "v{} — Includes responsive {} starter pages, dark/light alternate tokens, and full WCAG contrast verification.",
            theme.version,
            theme.templates.len()
        );
    }

    let push_badge = |badges: &mut Vec<String>, badge: &str| {
        if !badges.iter().any(|b| b.eq_ignore_ascii_case(badge)) {
            badges.push(badge.to_string());
        }
    };
    if mp.contrast_ratio_milli >= 10000 {
        push_badge(&mut mp.collection_badges, "highest_wcag_contrast");
    }
    if theme.palette.surface_mode == "dark" {
        push_badge(&mut mp.collection_badges, "dark_mode_flagships");
    }
    if theme.palette.surface_mode == "paper"
        || theme
            .style_traits
            .iter()
            .any(|t| matches!(t.as_str(), "minimal" | "archival" | "paper"))
    {
        push_badge(&mut mp.collection_badges, "minimalist_paper_craft");
    }
    if theme.category == ThemeCategory::CommunityOrg
        || matches!(
            mp.genre.as_str(),
            "academic_cv" | "cohort_academy" | "civic_collective" | "nonprofit_philanthropy"
        )
    {
        push_badge(&mut mp.collection_badges, "community_civic_impact");
    }
}
