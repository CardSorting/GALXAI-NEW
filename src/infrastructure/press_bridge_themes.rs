// [LAYER: INFRASTRUCTURE]
//! Coherent atomic persistence for microsite theme application, overrides, and rollback
//! while strictly preserving user-owned `pages` and locked `HEAV3NS-PRESS` core files.

use std::collections::HashSet;

use chrono::Utc;

use crate::domain::types::{
    builtin_theme_catalog, validate_css_token_value, validate_micro_files,
    validate_tenant_ownership, CmsAppFile, CmsAppRecord, CmsFileLayer, CmsPageOverlay, FabricError,
    SiteThemeBinding, ThemeUserOverrides, PRESS_RUNTIME_PATH,
};
use crate::infrastructure::press_bridge::Heav3nsPressBridge;

impl Heav3nsPressBridge {
    pub(crate) fn commit_theme_mutation_inner(
        &self,
        tenant_id: &str,
        app_id: &str,
        binding: SiteThemeBinding,
        updated_files: Vec<CmsAppFile>,
        appended_pages: Vec<CmsPageOverlay>,
    ) -> Result<CmsAppRecord, FabricError> {
        let app_mtx = self.app_mutex(tenant_id, app_id);
        let _app_guard = app_mtx
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let _peer_guard = self.lock_app_peers(tenant_id, app_id)?;

        let mut app = self
            .load_app_coherent(tenant_id, app_id)
            .ok_or_else(|| FabricError::ArtifactNotFound(format!("cms app '{app_id}'")))?;
        validate_tenant_ownership(tenant_id, &app.tenant_id)?;

        let existing_core = app
            .files
            .iter()
            .find(|f| f.path == PRESS_RUNTIME_PATH || f.layer == CmsFileLayer::PressCore)
            .cloned();

        if !updated_files.is_empty() {
            let sanitized = Self::sanitize_files_with_micro(updated_files);
            validate_micro_files(&sanitized, existing_core.as_ref())?;

            let replaced_paths: HashSet<&str> = sanitized.iter().map(|f| f.path.as_str()).collect();
            let mut next_files: Vec<CmsAppFile> = Vec::with_capacity(app.files.len() + 2);
            for existing in &app.files {
                if existing.path == PRESS_RUNTIME_PATH
                    || existing.layer == CmsFileLayer::PressCore
                    || !replaced_paths.contains(existing.path.as_str())
                {
                    next_files.push(existing.clone());
                }
            }
            for f in sanitized {
                if f.path != PRESS_RUNTIME_PATH && f.layer != CmsFileLayer::PressCore {
                    next_files.push(f);
                }
            }
            validate_micro_files(&next_files, existing_core.as_ref())?;
            app.files = next_files;
        }

        // Preserve 100% of existing user-owned pages; only append missing template slugs when asked.
        if !appended_pages.is_empty() {
            let existing_slugs: HashSet<String> =
                app.pages.iter().map(|p| p.slug.clone()).collect();
            let clean_extra = Self::sanitize_pages_with_micro(appended_pages);
            for page in clean_extra {
                if !existing_slugs.contains(&page.slug) {
                    app.pages.push(page);
                }
            }
        }

        app.theme_binding = Some(binding);
        app.micro_revision += 1;
        app.updated_at = Utc::now();

        if app.published.is_some() {
            app.pages = self.normalize_pages_via_press(tenant_id, &app.pages)?;
            let bundle_payload = serde_json::to_vec(&serde_json::json!({
                "runtime": "HEAV3NS-PRESS",
                "micro_engine": "HEAV3NS-MICRO",
                "tenant_id": tenant_id,
                "app_id": app_id,
                "micro_revision": app.micro_revision,
                "theme_binding": app.theme_binding,
                "files": app.files,
                "pages": app.pages,
            }))
            .map_err(|e| FabricError::BadRequest(format!("failed to serialize CMS bundle: {e}")))?;
            let (_, bundle_cas_hash) = self.r2.put_cas_blob(tenant_id, bundle_payload);
            if let Some(ref mut pub_rec) = app.published {
                pub_rec.micro_revision = app.micro_revision;
                pub_rec.bundle_cas_hash = bundle_cas_hash;
            }
        }

        self.persist_app_coherent(&app)?;
        Ok(app)
    }

    pub(crate) fn sync_binding_from_micro_files(&self, app: &mut CmsAppRecord) {
        let Some(ref mut binding) = app.theme_binding else {
            return;
        };
        let Some(pages_file) = app.files.iter().find(|f| f.path == "src/micro/pages.ts") else {
            return;
        };
        let Some(anchor) = pages_file.content.find("MICRO_THEME") else {
            return;
        };
        let after = &pages_file.content[anchor..];
        let Some(open) = after.find('{') else {
            return;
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
        let Some(end) = end_idx else {
            return;
        };
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&rest[..=end]) {
            if let Some(tid) = val
                .get("themeId")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty() && validate_css_token_value("themeId", s).is_ok())
            {
                if tid != binding.theme_id {
                    binding.theme_id = tid.to_string();
                    binding.theme_version = val
                        .get("themeVersion")
                        .and_then(|v| v.as_str())
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .unwrap_or("1.0.0")
                        .to_string();
                    binding.overrides = ThemeUserOverrides {
                        site_title: binding.overrides.site_title.clone(),
                        subtitle: binding.overrides.subtitle.clone(),
                        default_locale: binding.overrides.default_locale.clone(),
                        enabled_locales: binding.overrides.enabled_locales.clone(),
                        ..ThemeUserOverrides::default()
                    };
                }
            }

            let base_manifest = builtin_theme_catalog()
                .into_iter()
                .find(|m| m.theme_id == binding.theme_id);

            let valid_opt = |field: &str, v: Option<&str>, base: Option<&str>| -> Option<String> {
                let s = v?.trim();
                if s.is_empty() || validate_css_token_value(field, s).is_err() {
                    return None;
                }
                if base.is_some_and(|b| b == s) {
                    None
                } else {
                    Some(s.to_string())
                }
            };

            if let Some(s) = val
                .get("siteTitle")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                binding.overrides.site_title = Some(s.to_string());
            }
            if let Some(s) = val
                .get("subtitle")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                binding.overrides.subtitle = Some(s.to_string());
            }
            if let Some(s) = val
                .get("defaultLocale")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                binding.overrides.default_locale = Some(s.to_string());
            }
            if let Some(arr) = val.get("enabledLocales").and_then(|v| v.as_array()) {
                let list: Vec<String> = arr
                    .iter()
                    .filter_map(|x| x.as_str().map(|s| s.trim().to_string()))
                    .filter(|s| !s.is_empty())
                    .collect();
                if !list.is_empty() {
                    binding.overrides.enabled_locales = Some(list);
                }
            }

            binding.overrides.surface_mode = valid_opt(
                "surface",
                val.get("surface").and_then(|v| v.as_str()),
                base_manifest
                    .as_ref()
                    .map(|m| m.palette.surface_mode.as_str()),
            );
            binding.overrides.accent_key = valid_opt(
                "accentClass",
                val.get("accentClass").and_then(|v| v.as_str()),
                base_manifest
                    .as_ref()
                    .map(|m| m.palette.accent_key.as_str()),
            );
            binding.overrides.font_preset = valid_opt(
                "font",
                val.get("font").and_then(|v| v.as_str()),
                base_manifest
                    .as_ref()
                    .map(|m| m.typography.font_preset.as_str()),
            );
            binding.overrides.radius_preset = valid_opt(
                "radius",
                val.get("radius").and_then(|v| v.as_str()),
                base_manifest
                    .as_ref()
                    .map(|m| m.visual.radius_preset.as_str()),
            );
            binding.overrides.layout_mode = valid_opt(
                "layout",
                val.get("layout").and_then(|v| v.as_str()),
                base_manifest
                    .as_ref()
                    .map(|m| m.visual.layout_mode.as_str()),
            );
            binding.overrides.density = valid_opt(
                "density",
                val.get("density").and_then(|v| v.as_str()),
                base_manifest.as_ref().map(|m| m.visual.density.as_str()),
            );
            binding.overrides.header_style = valid_opt(
                "headerStyle",
                val.get("headerStyle").and_then(|v| v.as_str()),
                base_manifest
                    .as_ref()
                    .map(|m| m.visual.header_style.as_str()),
            );
            binding.overrides.footer_style = valid_opt(
                "footerStyle",
                val.get("footerStyle").and_then(|v| v.as_str()),
                base_manifest
                    .as_ref()
                    .map(|m| m.visual.footer_style.as_str()),
            );

            if let Some(cp) = val.get("customPalette").and_then(|v| v.as_object()) {
                binding.overrides.bg = valid_opt(
                    "bg",
                    cp.get("bg").and_then(|v| v.as_str()),
                    base_manifest.as_ref().map(|m| m.palette.bg.as_str()),
                );
                binding.overrides.surface = valid_opt(
                    "surface",
                    cp.get("surface").and_then(|v| v.as_str()),
                    base_manifest.as_ref().map(|m| m.palette.surface.as_str()),
                );
                binding.overrides.text = valid_opt(
                    "text",
                    cp.get("text").and_then(|v| v.as_str()),
                    base_manifest.as_ref().map(|m| m.palette.text.as_str()),
                );
                binding.overrides.muted = valid_opt(
                    "muted",
                    cp.get("muted").and_then(|v| v.as_str()),
                    base_manifest.as_ref().map(|m| m.palette.muted.as_str()),
                );
                binding.overrides.accent_solid = valid_opt(
                    "accent_solid",
                    cp.get("accent").and_then(|v| v.as_str()),
                    base_manifest
                        .as_ref()
                        .map(|m| m.palette.accent_solid.as_str()),
                );
                binding.overrides.accent = valid_opt(
                    "accent",
                    cp.get("accentPrimary").and_then(|v| v.as_str()),
                    base_manifest.as_ref().map(|m| m.palette.accent.as_str()),
                );
                binding.overrides.accent_secondary = valid_opt(
                    "accent_secondary",
                    cp.get("accentSecondary").and_then(|v| v.as_str()),
                    base_manifest
                        .as_ref()
                        .map(|m| m.palette.accent_secondary.as_str()),
                );
            }
        }
    }
}
