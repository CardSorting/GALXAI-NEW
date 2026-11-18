// [LAYER: DOMAIN]
//! Hybrid content-aware + similarity + Empirical Bayes theme recommendation engine
//! using deterministic linear feature scoring (0% I/O, zero agent orchestration).

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::domain::cms::models::CmsPageOverlay;
use crate::domain::cms::themes::manifest::ThemeManifest;
use crate::domain::cms::themes::ml::{
    cluster_themes_kmeans, cosine_similarity, extract_theme_features, ThemeBehaviorStats,
};
use crate::domain::cms::themes::responses::ThemeRecommendationRequest;
use crate::domain::cms::themes::templates::ThemeCategory;

/// Lightweight statistical summary extracted from existing microsite pages (never mutating content).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SiteContentProfile {
    pub page_count: usize,
    pub avg_words_per_page: f64,
    pub has_pricing_or_commerce: bool,
    pub has_docs_or_technical_terms: bool,
    pub has_portfolio_or_gallery: bool,
    pub has_bio_links: bool,
    pub has_hospitality_or_menu: bool,
    pub has_events_or_schedule: bool,
    pub has_academic_or_cv: bool,
}

/// Ranked recommendation record explaining *why* a theme fits the user's microsite & preferences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeRecommendation {
    pub theme_id: String,
    pub name: String,
    pub category: ThemeCategory,
    pub score_milli: u32,
    pub content_affinity_milli: u32,
    pub similarity_milli: u32,
    pub empirical_bayes_rate_milli: u32,
    pub style_cluster: String,
    pub reasons: Vec<String>,
}

pub fn profile_site_content(pages: &[CmsPageOverlay]) -> SiteContentProfile {
    if pages.is_empty() {
        return SiteContentProfile::default();
    }
    let mut total_words = 0usize;
    let mut has_pricing_or_commerce = false;
    let mut has_docs_or_technical_terms = false;
    let mut has_portfolio_or_gallery = false;
    let mut has_bio_links = false;
    let mut has_hospitality_or_menu = false;
    let mut has_events_or_schedule = false;
    let mut has_academic_or_cv = false;

    for p in pages {
        total_words += p.summary.split_whitespace().count();
        for b in &p.body {
            total_words += b.split_whitespace().count();
        }
        let blob = format!(
            "{} {} {}",
            p.slug.to_ascii_lowercase(),
            p.title.to_ascii_lowercase(),
            p.summary.to_ascii_lowercase()
        );
        if blob.contains("shop")
            || blob.contains("price")
            || blob.contains("pricing")
            || blob.contains("store")
            || blob.contains("catalog")
        {
            has_pricing_or_commerce = true;
        }
        if blob.contains("doc")
            || blob.contains("api")
            || blob.contains("guide")
            || blob.contains("reference")
            || blob.contains("architecture")
        {
            has_docs_or_technical_terms = true;
        }
        if blob.contains("work")
            || blob.contains("portfolio")
            || blob.contains("studio")
            || blob.contains("gallery")
            || blob.contains("case")
        {
            has_portfolio_or_gallery = true;
        }
        if blob.contains("menu")
            || blob.contains("dining")
            || blob.contains("reservation")
            || blob.contains("clinic")
            || blob.contains("wellness")
        {
            has_hospitality_or_menu = true;
        }
        if blob.contains("event")
            || blob.contains("schedule")
            || blob.contains("summit")
            || blob.contains("conference")
            || blob.contains("curriculum")
        {
            has_events_or_schedule = true;
        }
        if blob.contains("publication")
            || blob.contains("research")
            || blob.contains("curriculum vitae")
            || blob.contains("faculty")
        {
            has_academic_or_cv = true;
        }
        for sec in &p.sections {
            let kind = sec.get("type").and_then(|v| v.as_str()).unwrap_or("");
            match kind {
                "pricing_tiers" => has_pricing_or_commerce = true,
                "gallery" => has_portfolio_or_gallery = true,
                "links" => has_bio_links = true,
                "timeline" => has_events_or_schedule = true,
                _ => {}
            }
        }
    }

    SiteContentProfile {
        page_count: pages.len(),
        avg_words_per_page: (total_words as f64) / (pages.len() as f64),
        has_pricing_or_commerce,
        has_docs_or_technical_terms,
        has_portfolio_or_gallery,
        has_bio_links,
        has_hospitality_or_menu,
        has_events_or_schedule,
        has_academic_or_cv,
    }
}

/// Empirical Bayes Beta-Binomial conversion rate: (alpha_0 + applies) / (alpha_0 + beta_0 + previews + rollbacks).
pub fn empirical_bayes_conversion_rate(stats: ThemeBehaviorStats) -> f64 {
    let alpha0 = 2.0;
    let beta0 = 4.0;
    let num = alpha0 + (stats.applies as f64);
    let den = alpha0 + beta0 + (stats.previews as f64) + (stats.rollbacks as f64);
    (num / den).clamp(0.0, 1.0)
}

pub fn recommend_themes(
    themes: &[ThemeManifest],
    req: &ThemeRecommendationRequest,
    content_profile: Option<&SiteContentProfile>,
    stats_map: &BTreeMap<String, ThemeBehaviorStats>,
) -> Vec<ThemeRecommendation> {
    if themes.is_empty() {
        return vec![];
    }
    let vectors: Vec<_> = themes.iter().map(extract_theme_features).collect();
    let vec_by_id: HashMap<&str, &[f64; 18]> = vectors
        .iter()
        .map(|v| (v.theme_id.as_str(), &v.features))
        .collect();
    let anchor_vec = req
        .similar_to_theme_id
        .as_deref()
        .and_then(|id| vec_by_id.get(id).copied());

    let (clusters, _) = cluster_themes_kmeans(themes, 3.min(themes.len()));
    let mut cluster_by_theme: HashMap<&str, &str> = HashMap::new();
    for cl in &clusters {
        for m in &cl.member_theme_ids {
            cluster_by_theme.insert(m.as_str(), cl.label.as_str());
        }
    }

    let pref_cat = req
        .preferred_category
        .as_deref()
        .and_then(|c| ThemeCategory::parse(c).ok());

    let mut out = Vec::with_capacity(themes.len());
    for (idx, theme) in themes.iter().enumerate() {
        let feat = &vectors[idx].features;
        let mut reasons = Vec::new();
        let mut affinity = 0.25;

        if let Some(cat) = pref_cat {
            if theme.category == cat {
                affinity += 0.35;
                reasons.push(format!("Matches {} category", cat.display_name()));
            }
        }
        if let Some(ref g) = req.preferred_genre {
            let needle = g.trim().to_ascii_lowercase();
            if !needle.is_empty()
                && theme
                    .marketplace
                    .genre
                    .to_ascii_lowercase()
                    .contains(&needle)
            {
                affinity += 0.25;
                reasons.push(format!("Tailored to {} genre", theme.marketplace.genre));
            }
        }
        if let Some(ref prof_req) = req.preferred_profession {
            let needle = prof_req.trim().to_ascii_lowercase();
            if !needle.is_empty()
                && (theme
                    .marketplace
                    .professions
                    .iter()
                    .any(|p| p.to_ascii_lowercase().contains(&needle))
                    || theme
                        .marketplace
                        .industry_verticals
                        .iter()
                        .any(|v| v.to_ascii_lowercase().contains(&needle)))
            {
                affinity += 0.25;
                reasons.push(format!("Ideal for {prof_req}"));
            }
        }
        if let Some(ref surf) = req.preferred_surface {
            if theme.palette.surface_mode.eq_ignore_ascii_case(surf.trim()) {
                affinity += 0.15;
                reasons.push(format!("Uses {} surface", theme.palette.surface_mode));
            }
        }
        if let Some(ref lay) = req.preferred_layout {
            if theme.visual.layout_mode.eq_ignore_ascii_case(lay.trim()) {
                affinity += 0.15;
                reasons.push(format!("Uses {} layout", theme.visual.layout_mode));
            }
        }
        if !req.style_tags.is_empty() {
            let mut hits = 0usize;
            for tag in &req.style_tags {
                let needle = tag.trim().to_ascii_lowercase();
                if !needle.is_empty()
                    && (theme.tags.iter().any(|t| t.to_ascii_lowercase() == needle)
                        || theme
                            .style_traits
                            .iter()
                            .any(|t| t.to_ascii_lowercase() == needle))
                {
                    hits += 1;
                }
            }
            if hits > 0 {
                affinity += (0.20 * (hits as f64 / req.style_tags.len() as f64)).min(0.20);
                reasons.push(format!("Matches {hits} requested style trait(s)"));
            }
        }

        if let Some(prof) = content_profile {
            if prof.has_pricing_or_commerce && (feat[16] > 0.5 || feat[15] > 0.5) {
                affinity += 0.14;
                reasons.push("Supports commerce & pricing tier blocks".to_string());
            }
            if prof.has_docs_or_technical_terms && feat[14] > 0.5 {
                affinity += 0.14;
                reasons.push("Structured outline layout fits technical pages".to_string());
            }
            if prof.has_portfolio_or_gallery && (feat[13] > 0.5 || feat[15] > 0.5) {
                affinity += 0.12;
                reasons.push("Showcase & gallery blocks fit visual work".to_string());
            }
            if prof.avg_words_per_page >= 60.0 && feat[6] > 0.5 {
                affinity += 0.10;
                reasons.push("Serif reading scale tuned for long-form copy".to_string());
            }
            if prof.has_bio_links && theme.components.iter().any(|c| c.kind == "links") {
                affinity += 0.08;
                reasons.push("Includes Link-in-Bio channel components".to_string());
            }
            if prof.has_hospitality_or_menu
                && matches!(
                    theme.marketplace.genre.as_str(),
                    "restaurant_hospitality" | "wellness_clinic" | "local_business_services"
                )
            {
                affinity += 0.14;
                reasons.push("Formatted for hospitality menus, services, & visits".to_string());
            }
            if prof.has_events_or_schedule
                && matches!(
                    theme.marketplace.genre.as_str(),
                    "conference_event" | "cohort_academy" | "civic_collective"
                )
            {
                affinity += 0.14;
                reasons.push("Includes timeline agendas for events & cohorts".to_string());
            }
            if prof.has_academic_or_cv && theme.marketplace.genre == "academic_cv" {
                affinity += 0.16;
                reasons.push("Tailored for scholarly CV & publication archives".to_string());
            }
        }
        let content_affinity = affinity.clamp(0.0, 1.0);

        let sim = anchor_vec
            .map(|a| cosine_similarity(a, feat))
            .unwrap_or(0.5);
        if anchor_vec.is_some()
            && req.similar_to_theme_id.as_deref() != Some(theme.theme_id.as_str())
            && sim >= 0.85
        {
            reasons.push(format!("High feature similarity ({:.0}%)", sim * 100.0));
        }

        let stats = stats_map.get(&theme.theme_id).copied().unwrap_or_default();
        let eb_rate = empirical_bayes_conversion_rate(stats);
        if stats.applies > 0 {
            reasons.push(format!(
                "Empirical Bayes selection score {:.0}% ({} applies)",
                eb_rate * 100.0,
                stats.applies
            ));
        }
        if reasons.is_empty() {
            reasons.push(format!(
                "{} layout in {}",
                theme.visual.layout_mode,
                theme.category.display_name()
            ));
        }

        let score = if anchor_vec.is_some() {
            0.40 * content_affinity + 0.40 * sim + 0.20 * eb_rate
        } else {
            0.65 * content_affinity + 0.10 * sim + 0.25 * eb_rate
        };
        let penalty = if req.similar_to_theme_id.as_deref() == Some(theme.theme_id.as_str()) {
            0.35
        } else {
            1.0
        };
        let final_score = (score * penalty).clamp(0.0, 1.0);

        out.push(ThemeRecommendation {
            theme_id: theme.theme_id.clone(),
            name: theme.name.clone(),
            category: theme.category,
            score_milli: (final_score * 1000.0).round() as u32,
            content_affinity_milli: (content_affinity * 1000.0).round() as u32,
            similarity_milli: (sim * 1000.0).round() as u32,
            empirical_bayes_rate_milli: (eb_rate * 1000.0).round() as u32,
            style_cluster: cluster_by_theme
                .get(theme.theme_id.as_str())
                .copied()
                .unwrap_or("General")
                .to_string(),
            reasons,
        });
    }

    out.sort_by(|a, b| {
        b.score_milli
            .cmp(&a.score_milli)
            .then_with(|| a.theme_id.cmp(&b.theme_id))
    });
    if let Some(limit) = req.limit {
        out.truncate(limit.max(1));
    }
    out
}
