// [LAYER: DOMAIN]
//! Deterministic marketplace metadata and starter page-flow enrichment for builtin themes (0% I/O).

use crate::domain::cms::themes::manifest::ThemeManifest;
use crate::domain::cms::themes::templates::ThemeCategory;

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

    enrich_theme_template_flows(theme);
}

fn has_section_type(sections: &[serde_json::Value], kind: &str) -> bool {
    sections
        .iter()
        .any(|s| s.get("type").and_then(|v| v.as_str()) == Some(kind))
}

fn enrich_theme_template_flows(theme: &mut ThemeManifest) {
    let theme_name = theme.name.clone();
    let profession = theme
        .marketplace
        .professions
        .first()
        .cloned()
        .unwrap_or_else(|| theme.category.display_name().to_string());
    let vertical = theme
        .marketplace
        .industry_verticals
        .first()
        .cloned()
        .unwrap_or_else(|| theme.category.display_name().to_string());
    let primary_uc = theme
        .marketplace
        .use_cases
        .first()
        .cloned()
        .unwrap_or_else(|| "Get Started".to_string());
    let second_uc = theme
        .marketplace
        .use_cases
        .get(1)
        .cloned()
        .unwrap_or_else(|| "Explore Offerings".to_string());
    let ratio = format!(
        "{:.1}:1",
        (theme.marketplace.contrast_ratio_milli as f64) / 1000.0
    );
    let category = theme.category;

    for (idx, tpl) in theme.templates.iter_mut().enumerate() {
        let slug_low = tpl.slug.to_ascii_lowercase();
        if idx == 0 || slug_low == "home" {
            if !has_section_type(&tpl.sections, "stats") {
                tpl.sections.insert(
                    0,
                    serde_json::json!({
                        "id": format!("{}_flow_stats", tpl.template_id),
                        "type": "stats",
                        "heading": "Key Highlights",
                        "items": [
                            {"label": "Primary Specialty", "value": profession},
                            {"label": "Accessibility", "value": format!("{ratio} WCAG")},
                            {"label": "Focus Track", "value": primary_uc}
                        ]
                    }),
                );
            }
            if !has_section_type(&tpl.sections, "feature_split") {
                tpl.sections.push(serde_json::json!({
                    "id": format!("{}_flow_split", tpl.template_id),
                    "type": "feature_split",
                    "heading": format!("How {theme_name} Works"),
                    "eyebrow": vertical,
                    "title": second_uc,
                    "description": tpl.summary,
                    "bullets": [
                        format!("Built specifically for {profession} storytelling"),
                        format!("Responsive flow across {} sections", tpl.badge),
                        "Preserves existing page copy across instant theme switches"
                    ]
                }));
            }
            if !has_section_type(&tpl.sections, "testimonials") {
                tpl.sections.push(serde_json::json!({
                    "id": format!("{}_flow_proof", tpl.template_id),
                    "type": "testimonials",
                    "heading": "Client & Reader Perspective",
                    "items": [
                        {
                            "quote": format!("{theme_name} organized our {primary_uc} and core narrative clearly from day one."),
                            "author": "Managing Partner",
                            "role": format!("{profession} · {vertical}")
                        }
                    ]
                }));
            }
            if !has_section_type(&tpl.sections, "cta") {
                tpl.sections.push(serde_json::json!({
                    "id": format!("{}_flow_cta", tpl.template_id),
                    "type": "cta",
                    "heading": format!("Ready to Launch {primary_uc}?"),
                    "subtext": format!("Start immediately with curated {theme_name} sections tailored to {profession} teams."),
                    "buttonLabel": primary_uc
                }));
            }
            continue;
        }

        if tpl.sections.len() >= 2 {
            continue;
        }

        let is_pricing = matches!(
            slug_low.as_str(),
            "pricing" | "editions" | "service" | "catalog" | "classes" | "offers" | "shop"
        );
        let is_contact = matches!(
            slug_low.as_str(),
            "contact"
                | "booking"
                | "appointments"
                | "visit"
                | "subscribe"
                | "stockists"
                | "join"
                | "support"
        );
        let is_work = matches!(
            slug_low.as_str(),
            "work"
                | "builds"
                | "works"
                | "gallery"
                | "projects"
                | "menu"
                | "recipes"
                | "pantry"
                | "collection"
        );

        if is_pricing && !has_section_type(&tpl.sections, "pricing_tiers") {
            let unit = if matches!(category, ThemeCategory::IndependentStorefront) {
                "$140"
            } else {
                "$490"
            };
            tpl.sections.push(serde_json::json!({
                "id": format!("{}_flow_tiers", tpl.template_id),
                "type": "pricing_tiers",
                "heading": tpl.title,
                "items": [
                    {
                        "name": format!("Core {primary_uc}"),
                        "price": unit,
                        "description": format!("Essential engagement for {profession} teams."),
                        "features": ["Direct onboarding", "Transparent deliverable scope", "Dedicated support"],
                        "ctaLabel": primary_uc
                    },
                    {
                        "name": format!("Complete {second_uc}"),
                        "price": "Custom",
                        "description": format!("Full-scope partnership across {vertical}."),
                        "features": ["Priority turnaround", "Quarterly strategy review", "Custom integrations"],
                        "ctaLabel": "Request Scope"
                    }
                ]
            }));
        } else if is_work && !has_section_type(&tpl.sections, "gallery") {
            tpl.sections.push(serde_json::json!({
                "id": format!("{}_flow_gallery", tpl.template_id),
                "type": "gallery",
                "heading": tpl.title,
                "items": [
                    {"title": format!("{primary_uc} Showcase"), "caption": format!("{profession} · Featured Plate"), "aspect": "16:10"},
                    {"title": format!("{second_uc} Edition"), "caption": format!("{vertical} · Highlight"), "aspect": "16:10"}
                ]
            }));
        } else if is_contact && !has_section_type(&tpl.sections, "faq") {
            tpl.sections.push(serde_json::json!({
                "id": format!("{}_flow_faq", tpl.template_id),
                "type": "faq",
                "heading": "Common Questions & Intake",
                "items": [
                    {"question": format!("How quickly do {profession} inquiries receive a response?"), "answer": "All inquiries submitted through direct channels are reviewed within one business day."},
                    {"question": "What details help prepare an initial scope?", "answer": format!("Share your timeline, goals around {primary_uc}, and preferred format.")}
                ]
            }));
        } else if !has_section_type(&tpl.sections, "timeline") {
            tpl.sections.push(serde_json::json!({
                "id": format!("{}_flow_timeline", tpl.template_id),
                "type": "timeline",
                "heading": tpl.title,
                "items": [
                    {"phase": "Phase 01", "title": primary_uc, "description": tpl.summary.clone()},
                    {"phase": "Phase 02", "title": second_uc, "description": format!("Structured delivery aligned with {vertical} standards.")}
                ]
            }));
        }

        if !has_section_type(&tpl.sections, "cta") {
            tpl.sections.push(serde_json::json!({
                "id": format!("{}_flow_cta", tpl.template_id),
                "type": "cta",
                "heading": format!("Continue with {theme_name}"),
                "subtext": format!("Explore {primary_uc} or connect directly with our {profession} desk."),
                "buttonLabel": primary_uc
            }));
        }
    }
}
