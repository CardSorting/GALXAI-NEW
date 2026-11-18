// [LAYER: CORE]
//! Core application orchestration for microsite theme discovery, non-destructive preview,
//! safe theme switching, overlay regeneration, SemVer upgrade/rollback, and ML recommendations.

use std::collections::HashSet;

use chrono::Utc;

use crate::domain::{
    build_marketplace_overview, cluster_themes_kmeans, profile_site_content, recommend_themes,
    resolve_tokens_with_overrides, validate_theme_overrides, ApplySiteThemeRequest, CmsAppFile,
    CmsAppRecord, CmsFileLayer, CmsPageOverlay, FabricError, PressRuntimeManifest,
    PreviewSiteThemeRequest, RollbackSiteThemeRequest, SiteThemeBinding, SiteThemeSnapshot,
    SiteThemeStateResponse, ThemeCatalogQuery, ThemeCompatibilityStatus, ThemeEventKind,
    ThemeManifest, ThemeMarketplaceOverview, ThemeRecommendation, ThemeRecommendationRequest,
    ThemeSemVer, ThemeStyleCluster, ThemeUserOverrides, ENGINE_COMPAT_VERSION,
    THEME_SCHEMA_VERSION_CURRENT,
};
use crate::execution::HeavensFabric;

const MAX_THEME_ROLLBACK_HISTORY: usize = 10;

fn extract_legacy_micro_json(app: &CmsAppRecord) -> serde_json::Value {
    let Some(pages_file) = app.files.iter().find(|f| f.path == "src/micro/pages.ts") else {
        return serde_json::Value::Null;
    };
    let Some(anchor) = pages_file.content.find("MICRO_THEME") else {
        return serde_json::Value::Null;
    };
    let after = &pages_file.content[anchor..];
    let Some(open) = after.find('{') else {
        return serde_json::Value::Null;
    };
    let rest = &after[open..];
    let mut depth = 0usize;
    let mut in_str = false;
    let mut esc = false;
    let mut end_idx = None;
    for (idx, ch) in rest.char_indices() {
        if in_str {
            if esc {
                esc = false;
            } else if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    end_idx = Some(idx);
                    break;
                }
            }
            _ => {}
        }
    }
    end_idx
        .and_then(|end| serde_json::from_str::<serde_json::Value>(&rest[..=end]).ok())
        .unwrap_or(serde_json::Value::Null)
}

fn legacy_overrides_from_app(app: &CmsAppRecord) -> (String, ThemeUserOverrides) {
    let val = extract_legacy_micro_json(app);
    let mut ov = ThemeUserOverrides::default();
    if let Some(s) = val
        .get("siteTitle")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        ov.site_title = Some(s.to_string());
    }
    if let Some(s) = val
        .get("subtitle")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        ov.subtitle = Some(s.to_string());
    }
    if let Some(s) = val
        .get("defaultLocale")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        ov.default_locale = Some(s.to_string());
    }
    if let Some(arr) = val.get("enabledLocales").and_then(|v| v.as_array()) {
        let list: Vec<String> = arr
            .iter()
            .filter_map(|x| x.as_str().map(|s| s.trim().to_string()))
            .filter(|s| !s.is_empty())
            .collect();
        if !list.is_empty() {
            ov.enabled_locales = Some(list);
        }
    }
    if let Some(s) = val.get("surface").and_then(|v| v.as_str()) {
        ov.surface_mode = Some(s.to_string());
    }
    if let Some(s) = val.get("accentClass").and_then(|v| v.as_str()) {
        ov.accent_key = Some(s.to_string());
    }
    if let Some(s) = val.get("font").and_then(|v| v.as_str()) {
        ov.font_preset = Some(s.to_string());
    }
    if let Some(s) = val.get("radius").and_then(|v| v.as_str()) {
        ov.radius_preset = Some(s.to_string());
    }
    if let Some(s) = val.get("layout").and_then(|v| v.as_str()) {
        ov.layout_mode = Some(s.to_string());
    }
    if let Some(s) = val.get("density").and_then(|v| v.as_str()) {
        ov.density = Some(s.to_string());
    }
    let inferred = match val.get("themeId").and_then(|v| v.as_str()) {
        Some(id) if !id.trim().is_empty() => id.trim().to_string(),
        _ => match (
            val.get("layout").and_then(|v| v.as_str()),
            val.get("surface").and_then(|v| v.as_str()),
        ) {
            (Some("editorial"), _) => "broadsheet-gazette".to_string(),
            (Some("docs"), _) => "lexicon-counsel".to_string(),
            (Some("garden"), _) => "commons-civic".to_string(),
            (_, Some("paper")) => "atelier-folio".to_string(),
            (_, Some("light")) => "harbor-craft".to_string(),
            _ => "velocity-launch".to_string(),
        },
    };
    (inferred, ov)
}

fn merge_overrides(
    base: &ThemeUserOverrides,
    patch: Option<&ThemeUserOverrides>,
    preserve_all: bool,
) -> ThemeUserOverrides {
    let mut next = if preserve_all {
        base.clone()
    } else {
        ThemeUserOverrides {
            site_title: base.site_title.clone(),
            subtitle: base.subtitle.clone(),
            default_locale: base.default_locale.clone(),
            enabled_locales: base.enabled_locales.clone(),
            ..ThemeUserOverrides::default()
        }
    };
    let Some(p) = patch else {
        return next;
    };
    if p.site_title.is_some() {
        next.site_title = p.site_title.clone();
    }
    if p.subtitle.is_some() {
        next.subtitle = p.subtitle.clone();
    }
    if p.accent.is_some() {
        next.accent = p.accent.clone();
    }
    if p.accent_secondary.is_some() {
        next.accent_secondary = p.accent_secondary.clone();
    }
    if p.accent_solid.is_some() {
        next.accent_solid = p.accent_solid.clone();
    }
    if p.bg.is_some() {
        next.bg = p.bg.clone();
    }
    if p.surface.is_some() {
        next.surface = p.surface.clone();
    }
    if p.text.is_some() {
        next.text = p.text.clone();
    }
    if p.muted.is_some() {
        next.muted = p.muted.clone();
    }
    if p.surface_mode.is_some() {
        next.surface_mode = p.surface_mode.clone();
    }
    if p.accent_key.is_some() {
        next.accent_key = p.accent_key.clone();
    }
    if p.font_preset.is_some() {
        next.font_preset = p.font_preset.clone();
    }
    if p.radius_preset.is_some() {
        next.radius_preset = p.radius_preset.clone();
    }
    if p.layout_mode.is_some() {
        next.layout_mode = p.layout_mode.clone();
    }
    if p.header_style.is_some() {
        next.header_style = p.header_style.clone();
    }
    if p.footer_style.is_some() {
        next.footer_style = p.footer_style.clone();
    }
    if p.density.is_some() {
        next.density = p.density.clone();
    }
    if p.default_locale.is_some() {
        next.default_locale = p.default_locale.clone();
    }
    if p.enabled_locales.is_some() {
        next.enabled_locales = p.enabled_locales.clone();
    }
    next
}

fn serialize_theme_overlay_files(
    app_name: &str,
    app_desc: &str,
    manifest: &ThemeManifest,
    overrides: &ThemeUserOverrides,
    pages: &[CmsPageOverlay],
) -> Vec<CmsAppFile> {
    let (pal, typ, vis) = resolve_tokens_with_overrides(manifest, overrides);
    let site_title = overrides
        .site_title
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(app_name);
    let subtitle = overrides
        .subtitle
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(app_desc);

    let mut theme_obj = serde_json::json!({
        "siteTitle": site_title,
        "subtitle": subtitle,
        "accentClass": pal.accent_key,
        "surface": pal.surface_mode,
        "font": typ.font_preset,
        "radius": vis.radius_preset,
        "layout": vis.layout_mode,
        "density": vis.density,
        "headerStyle": vis.header_style,
        "footerStyle": vis.footer_style,
        "heroStyle": vis.hero_style,
        "shadowStyle": vis.shadow_style,
        "maxWidthPx": vis.max_width_px,
        "gridMinColPx": vis.grid_min_col_px,
        "radiusCardPx": vis.radius_card_px,
        "radiusHeroPx": vis.radius_hero_px,
        "radiusButtonPx": vis.radius_button_px,
        "mobileBpPx": vis.mobile_bp_px,
        "tabletBpPx": vis.tablet_bp_px,
        "headingFont": typ.heading_font,
        "bodyFont": typ.body_font,
        "themeId": manifest.theme_id,
        "themeVersion": manifest.version,
        "customPalette": {
            "bg": pal.bg,
            "surface": pal.surface,
            "surface2": pal.surface_2,
            "border": pal.border,
            "text": pal.text,
            "muted": pal.muted,
            "accent": pal.accent_solid,
            "accentPrimary": pal.accent,
            "accentSecondary": pal.accent_secondary,
            "accentSoft": pal.surface_2,
            "accentText": pal.accent_solid,
            "heroTitleStart": pal.hero_title_start,
            "heroTitleEnd": pal.hero_title_end
        }
    });
    if let Some(ref loc) = overrides.default_locale {
        theme_obj["defaultLocale"] = serde_json::json!(loc);
    }
    if let Some(ref locs) = overrides.enabled_locales {
        theme_obj["enabledLocales"] = serde_json::json!(locs);
    }

    let pages_json = serde_json::to_string_pretty(pages).unwrap_or_else(|_| "[]".to_string());
    let theme_json = serde_json::to_string_pretty(&theme_obj).unwrap_or_else(|_| "{}".to_string());
    let pages_ts = format!(
        "// HEAV3NS-MICRO Page & Theme Overlay (edits here never mutate HEAV3NS-PRESS core)\nexport const MICRO_THEME = {theme_json};\n\nexport const CMS_PAGES = {pages_json};\n"
    );

    let (pad, gap) = match vis.density.as_str() {
        "compact" => ("1.15rem", "0.9rem"),
        "airy" => ("2.1rem", "1.65rem"),
        _ => ("1.6rem", "1.25rem"),
    };
    let styles_css = format!(
        "/* HEAV3NS-MICRO Theme Variables ({id} v{ver}) */\n:root {{\n  --cms-bg: {bg};\n  --cms-surface: {surface};\n  --cms-border: {border};\n  --cms-text: {text};\n  --cms-muted: {muted};\n  --cms-accent: {accent};\n  --cms-accent-soft: {soft};\n  --cms-accent-text: {accent};\n  --cms-radius: {radius}px;\n  --cms-font: {font};\n  --cms-font-heading: {hfont};\n  --cms-pad: {pad};\n  --cms-gap: {gap};\n  --cms-max-w: {max_w}px;\n}}\n",
        id = manifest.theme_id,
        ver = manifest.version,
        bg = pal.bg,
        surface = pal.surface,
        border = pal.border,
        text = pal.text,
        muted = pal.muted,
        accent = pal.accent_solid,
        soft = pal.surface_2,
        radius = vis.radius_card_px,
        font = typ.body_font,
        hfont = typ.heading_font,
        max_w = vis.max_width_px,
    );

    vec![
        CmsAppFile {
            path: "src/micro/pages.ts".to_string(),
            content: pages_ts,
            language: "tsx".to_string(),
            read_only: false,
            layer: CmsFileLayer::MicroOverlay,
        },
        CmsAppFile {
            path: "src/styles.css".to_string(),
            content: styles_css,
            language: "css".to_string(),
            read_only: false,
            layer: CmsFileLayer::ReactClient,
        },
    ]
}

fn templates_to_pages(manifest: &ThemeManifest) -> Vec<CmsPageOverlay> {
    let now = Utc::now();
    manifest
        .templates
        .iter()
        .map(|tpl| CmsPageOverlay {
            slug: tpl.slug.clone(),
            title: tpl.title.clone(),
            badge: tpl.badge.clone(),
            summary: tpl.summary.clone(),
            body: tpl.body.clone(),
            sections: tpl.sections.clone(),
            nav_placement: tpl.nav_placement.clone(),
            nav_group: tpl.nav_group.clone(),
            translations: Default::default(),
            version: 1,
            sha256_hash: String::new(),
            updated_at: Some(now),
        })
        .collect()
}

impl HeavensFabric {
    pub fn resolve_app_theme_state(
        &self,
        tenant_id: &str,
        app_id: &str,
    ) -> Result<SiteThemeStateResponse, FabricError> {
        let app = self.cms_bridge.get_app(tenant_id, app_id)?;
        let (active_binding, compatibility) = match app.theme_binding.clone() {
            Some(b) => (b, ThemeCompatibilityStatus::Compatible),
            None => {
                let (inferred_id, legacy_ov) = legacy_overrides_from_app(&app);
                let manifest = self
                    .cms_themes
                    .get_theme(Some(tenant_id), &inferred_id, None)?;
                (
                    SiteThemeBinding {
                        theme_id: manifest.theme_id,
                        theme_version: manifest.version,
                        schema_version: THEME_SCHEMA_VERSION_CURRENT,
                        overrides: legacy_ov,
                        applied_at: app.updated_at,
                        rollback_history: vec![],
                    },
                    ThemeCompatibilityStatus::AutoMigrated,
                )
            }
        };

        let resolved_manifest = self.cms_themes.get_theme(
            Some(tenant_id),
            &active_binding.theme_id,
            Some(&active_binding.theme_version),
        )?;
        let latest = self
            .cms_themes
            .get_theme(Some(tenant_id), &active_binding.theme_id, None)?;
        let cur_ver = ThemeSemVer::parse(&active_binding.theme_version)?;
        let lat_ver = ThemeSemVer::parse(&latest.version)?;
        let available_upgrade_version = (lat_ver > cur_ver
            && lat_ver.is_compatible_upgrade_from(&cur_ver))
        .then_some(latest.version);

        Ok(SiteThemeStateResponse {
            app_id: app.app_id,
            active_binding,
            resolved_manifest,
            compatibility,
            available_upgrade_version,
        })
    }

    pub fn preview_standalone_theme_app(
        &self,
        viewer_tenant: Option<&str>,
        theme_id: &str,
        version: Option<&str>,
    ) -> Result<CmsAppRecord, FabricError> {
        let manifest = self
            .cms_themes
            .get_theme(viewer_tenant, theme_id, version)?;
        let _ = self.cms_themes.record_theme_event(
            viewer_tenant,
            &manifest.theme_id,
            ThemeEventKind::Preview,
        );
        let now = Utc::now();
        let binding = SiteThemeBinding {
            theme_id: manifest.theme_id.clone(),
            theme_version: manifest.version.clone(),
            schema_version: manifest.schema_version,
            overrides: ThemeUserOverrides::default(),
            applied_at: now,
            rollback_history: vec![],
        };
        let pages = templates_to_pages(&manifest);
        let files = serialize_theme_overlay_files(
            &manifest.name,
            &manifest.tagline,
            &manifest,
            &binding.overrides,
            &pages,
        );
        Ok(CmsAppRecord {
            app_id: format!("preview_{}", manifest.theme_id),
            tenant_id: viewer_tenant.unwrap_or("preview").to_string(),
            name: manifest.name,
            description: manifest.tagline,
            model: format!("Theme v{}", manifest.version),
            pool_id: None,
            runtime_manifest: PressRuntimeManifest::for_site(manifest.category.display_name()),
            files,
            pages,
            micro_revision: 1,
            theme_binding: Some(binding),
            published: None,
            created_at: now,
            updated_at: now,
        })
    }

    pub fn preview_theme_on_existing_app(
        &self,
        tenant_id: &str,
        app_id: &str,
        req: PreviewSiteThemeRequest,
    ) -> Result<(CmsAppRecord, ThemeCompatibilityStatus), FabricError> {
        let mut app = self.cms_bridge.get_app(tenant_id, app_id)?;
        let manifest =
            self.cms_themes
                .get_theme(Some(tenant_id), &req.theme_id, req.version.as_deref())?;
        let prior_overrides = app
            .theme_binding
            .as_ref()
            .map(|b| b.overrides.clone())
            .unwrap_or_else(|| legacy_overrides_from_app(&app).1);
        let overrides = merge_overrides(&prior_overrides, req.overrides.as_ref(), true);
        validate_theme_overrides(&overrides, &manifest)?;

        let _ = self.cms_themes.record_theme_event(
            Some(tenant_id),
            &manifest.theme_id,
            ThemeEventKind::Preview,
        );

        let files = serialize_theme_overlay_files(
            &app.name,
            &app.description,
            &manifest,
            &overrides,
            &app.pages,
        );
        app.theme_binding = Some(SiteThemeBinding {
            theme_id: manifest.theme_id,
            theme_version: manifest.version,
            schema_version: manifest.schema_version,
            overrides,
            applied_at: Utc::now(),
            rollback_history: vec![],
        });
        app.files = files;
        Ok((app, ThemeCompatibilityStatus::Compatible))
    }

    pub fn apply_theme_to_app(
        &self,
        tenant_id: &str,
        app_id: &str,
        req: ApplySiteThemeRequest,
    ) -> Result<CmsAppRecord, FabricError> {
        let app = self.cms_bridge.get_app(tenant_id, app_id)?;
        let manifest =
            self.cms_themes
                .get_theme(Some(tenant_id), &req.theme_id, req.version.as_deref())?;
        if manifest.schema_version > THEME_SCHEMA_VERSION_CURRENT {
            return Err(FabricError::BadRequest(format!(
                "theme schema {} incompatible with engine {}",
                manifest.schema_version, ENGINE_COMPAT_VERSION
            )));
        }

        let (prev_id, prev_ver, prev_schema, prev_ov, mut history) =
            match app.theme_binding.as_ref() {
                Some(b) => (
                    b.theme_id.clone(),
                    b.theme_version.clone(),
                    b.schema_version,
                    b.overrides.clone(),
                    b.rollback_history.clone(),
                ),
                None => {
                    let (legacy_id, legacy_ov) = legacy_overrides_from_app(&app);
                    (legacy_id, "1.0.0".to_string(), 1, legacy_ov, vec![])
                }
            };

        history.push(SiteThemeSnapshot {
            revision: app.micro_revision,
            theme_id: prev_id,
            theme_version: prev_ver,
            schema_version: prev_schema,
            overrides: prev_ov.clone(),
            captured_at: Utc::now(),
        });
        if history.len() > MAX_THEME_ROLLBACK_HISTORY {
            let drop_n = history.len() - MAX_THEME_ROLLBACK_HISTORY;
            history.drain(0..drop_n);
        }

        let overrides = merge_overrides(&prev_ov, req.overrides.as_ref(), req.preserve_overrides);
        validate_theme_overrides(&overrides, &manifest)?;

        let appended_pages = if req.seed_missing_templates {
            let existing_slugs: HashSet<&str> = app.pages.iter().map(|p| p.slug.as_str()).collect();
            templates_to_pages(&manifest)
                .into_iter()
                .filter(|p| !existing_slugs.contains(p.slug.as_str()))
                .collect()
        } else {
            vec![]
        };

        let mut final_pages = app.pages.clone();
        final_pages.extend(appended_pages.clone());
        let files = serialize_theme_overlay_files(
            &app.name,
            &app.description,
            &manifest,
            &overrides,
            &final_pages,
        );
        let binding = SiteThemeBinding {
            theme_id: manifest.theme_id.clone(),
            theme_version: manifest.version.clone(),
            schema_version: manifest.schema_version,
            overrides,
            applied_at: Utc::now(),
            rollback_history: history,
        };
        let updated = self.cms_bridge.commit_theme_mutation(
            tenant_id,
            app_id,
            binding,
            files,
            appended_pages,
        )?;
        let _ = self.cms_themes.record_theme_event(
            Some(tenant_id),
            &manifest.theme_id,
            ThemeEventKind::Apply,
        );
        Ok(updated)
    }

    pub fn update_app_theme_overrides(
        &self,
        tenant_id: &str,
        app_id: &str,
        patch: ThemeUserOverrides,
    ) -> Result<CmsAppRecord, FabricError> {
        let state = self.resolve_app_theme_state(tenant_id, app_id)?;
        let app = self.cms_bridge.get_app(tenant_id, app_id)?;
        let manifest = state.resolved_manifest;
        let next_ov = merge_overrides(&state.active_binding.overrides, Some(&patch), true);
        validate_theme_overrides(&next_ov, &manifest)?;

        let mut history = state.active_binding.rollback_history.clone();
        history.push(SiteThemeSnapshot {
            revision: app.micro_revision,
            theme_id: state.active_binding.theme_id.clone(),
            theme_version: state.active_binding.theme_version.clone(),
            schema_version: state.active_binding.schema_version,
            overrides: state.active_binding.overrides.clone(),
            captured_at: Utc::now(),
        });
        if history.len() > MAX_THEME_ROLLBACK_HISTORY {
            let drop_n = history.len() - MAX_THEME_ROLLBACK_HISTORY;
            history.drain(0..drop_n);
        }

        let files = serialize_theme_overlay_files(
            &app.name,
            &app.description,
            &manifest,
            &next_ov,
            &app.pages,
        );
        let binding = SiteThemeBinding {
            theme_id: manifest.theme_id,
            theme_version: manifest.version,
            schema_version: manifest.schema_version,
            overrides: next_ov,
            applied_at: Utc::now(),
            rollback_history: history,
        };
        self.cms_bridge
            .commit_theme_mutation(tenant_id, app_id, binding, files, vec![])
    }

    pub fn rollback_app_theme(
        &self,
        tenant_id: &str,
        app_id: &str,
        req: RollbackSiteThemeRequest,
    ) -> Result<CmsAppRecord, FabricError> {
        let app = self.cms_bridge.get_app(tenant_id, app_id)?;
        let binding = app.theme_binding.as_ref().ok_or_else(|| {
            FabricError::BadRequest(
                "no theme binding rollback history exists for this site".to_string(),
            )
        })?;
        if binding.rollback_history.is_empty() {
            return Err(FabricError::BadRequest(
                "no previous theme checkpoint available to roll back".to_string(),
            ));
        }

        let mut next_history = binding.rollback_history.clone();
        let snap = match req.target_revision {
            Some(rev) => {
                let pos = next_history
                    .iter()
                    .rposition(|s| s.revision == rev)
                    .ok_or_else(|| {
                        FabricError::ArtifactNotFound(format!("theme checkpoint revision {rev}"))
                    })?;
                let chosen = next_history[pos].clone();
                next_history.truncate(pos);
                chosen
            }
            None => next_history.pop().ok_or_else(|| {
                FabricError::BadRequest("no theme checkpoint available".to_string())
            })?,
        };

        let manifest = self.cms_themes.get_theme(
            Some(tenant_id),
            &snap.theme_id,
            Some(&snap.theme_version),
        )?;
        let files = serialize_theme_overlay_files(
            &app.name,
            &app.description,
            &manifest,
            &snap.overrides,
            &app.pages,
        );
        let restored = SiteThemeBinding {
            theme_id: manifest.theme_id.clone(),
            theme_version: manifest.version.clone(),
            schema_version: manifest.schema_version,
            overrides: snap.overrides,
            applied_at: Utc::now(),
            rollback_history: next_history,
        };
        let updated =
            self.cms_bridge
                .commit_theme_mutation(tenant_id, app_id, restored, files, vec![])?;
        let _ = self.cms_themes.record_theme_event(
            Some(tenant_id),
            &binding.theme_id,
            ThemeEventKind::Rollback,
        );
        Ok(updated)
    }

    pub fn recommend_themes_for_request(
        &self,
        viewer_tenant: Option<&str>,
        req: ThemeRecommendationRequest,
    ) -> Result<Vec<ThemeRecommendation>, FabricError> {
        let themes = self
            .cms_themes
            .list_themes(viewer_tenant, &ThemeCatalogQuery::default());
        let profile = match (viewer_tenant, req.app_id.as_deref()) {
            (Some(tid), Some(aid)) if !aid.trim().is_empty() => {
                let app = self.cms_bridge.get_app(tid, aid)?;
                Some(profile_site_content(&app.pages))
            }
            _ => None,
        };
        let stats = self.cms_themes.get_behavior_stats(viewer_tenant);
        Ok(recommend_themes(&themes, &req, profile.as_ref(), &stats))
    }

    pub fn get_theme_clusters(
        &self,
        viewer_tenant: Option<&str>,
        k: usize,
    ) -> (Vec<ThemeStyleCluster>, f64) {
        let themes = self
            .cms_themes
            .list_themes(viewer_tenant, &ThemeCatalogQuery::default());
        cluster_themes_kmeans(&themes, k)
    }

    pub fn get_theme_marketplace_overview(
        &self,
        viewer_tenant: Option<&str>,
    ) -> ThemeMarketplaceOverview {
        let themes = self
            .cms_themes
            .list_themes(viewer_tenant, &ThemeCatalogQuery::default());
        build_marketplace_overview(&themes)
    }
}
