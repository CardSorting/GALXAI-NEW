<!-- [LAYER: UI] -->
# Commission 20: Microsite Theme & Template System Engineering Report

- **Commission Authority:** Executive Chair, MAJO ([`commission-20.md`](../commission-20.md))
- **Status:** Implemented and verified across Rust (`DOMAIN`, `INFRASTRUCTURE`, `CORE`, `UI`), Studio React Frontend, Cloudflare Workers/D1, and Documentation
- **Related Records:** [`spec/06-MICROSITE-THEME-AND-TEMPLATE-SPEC.md`](../spec/06-MICROSITE-THEME-AND-TEMPLATE-SPEC.md), [ADR-0010](adr/ADR-0010-hybrid-json-theme-and-template-architecture.md), [KB-12](knowledgebase/12-microsite-theme-and-template-system.md), [KB-04](knowledgebase/04-api-reference-and-delivery-modes.md)

---

## 1. Engineering Investigation Findings

Inspection of the pre-existing microsite platform confirmed a clean, modular foundation that Commission 20 extended directly without creating parallel services or adding crate dependencies:

1. **Microsite Rendering (`src/ui/cms_renderer.rs`, `cms_bio_renderer.rs`, `cms_portal_renderer.rs`)**: Static SSR and `/bio` / `/portal` pages read `MICRO_THEME` from `app.files` (`src/micro/pages.ts`), emit CSS custom properties (`:root`), and enforce strict CSP (`default-src 'self'; style-src 'self' 'unsafe-inline'`) with zero inline `<script>` blocks on static site host responses.
2. **Content & Page Schema (`src/domain/cms/models.rs`, `app.rs`)**: `CmsAppRecord` holds `pages: Vec<CmsPageOverlay>` (with 19-locale translations and untyped `sections` supporting 5 types: `stats`, `cards`, `faq`, `cta`, `links`), validated on publish by `HEAV3NS-PRESS` `ContentService` (`press_bridge_coherence.rs`).
3. **Persistence & Coherence (`src/infrastructure/press_bridge.rs`, `cms_coherence.rs`)**: All CMS records store as JSON documents in `R2ObjectStore` + CAS publish bundles coordinated by `CmsCoordinationDO` / Redis / disk locks; `Cargo.toml` intentionally contains zero SQLite/SQL driver crates.
4. **Studio Workbench (`frontend/src/components/workspace/CmsStudioPane.tsx`, `CmsDesignPanel.tsx`)**: Provided 5 inline presets (`DESIGN_PRESETS`) but lacked a browsable Theme Store, category filtering, template exploration, non-destructive candidate previews against real site pages, versioning, or rollback.
5. **Dual-Plane Auth & Isolation**: Platform `/v1/*` routes enforce lockstep RBAC across `src/domain/auth/roles.rs` and `cloudflare/src/worker_auth.ts`, alongside Commission 19 three-boundary liveness checks (`check_cms_app_mutable`).

---

## 2. Architecture, Serialization & Compatibility Decisions

- **Hybrid JSON + Indexed Metadata Model ([ADR-0010](adr/ADR-0010-hybrid-json-theme-and-template-architecture.md))**:
  - `ThemeManifest` (schema v1) encapsulates metadata, SemVer (`version`, `min_engine_version`), semantic `ThemeColorPalette`, self-contained `ThemeTypography`, layout/breakpoint `ThemeVisualTokens`, reusable `ThemeComponentSpec[]`, starter `ThemePageTemplate[]`, and explicit `overridable_fields`.
  - `SiteThemeBinding` attaches cleanly onto `CmsAppRecord` (`#[serde(default, skip_serializing_if = "Option::is_none")]`) with `overrides: ThemeUserOverrides` and up to 10 `SiteThemeSnapshot` rollback checkpoints.
  - Legacy `schema_version = 0` / `MICRO_THEME` configurations auto-migrate (`ThemeCompatibilityStatus::AutoMigrated`), while incompatible future major versions (`schema_version > 1`) fail fast (`400 Bad Request`).
  - Cloudflare D1 migration [`0010_cms_themes_and_bindings.sql`](../cloudflare/migrations/0010_cms_themes_and_bindings.sql) adds `cms_themes`, `cms_site_theme_bindings`, and `cms_theme_telemetry` with `CHECK (json_valid(...))`.

- **Content Preservation Guarantee**:
  - Applying or rolling back a theme updates only `theme_binding`, `src/micro/pages.ts` (`MICRO_THEME`), `src/styles.css`, and the published CAS bundle hash via `Heav3nsPressBridge::commit_theme_mutation_inner`. Existing `app.pages` (titles, body prose, sections, navigation, and 19-locale translations) and `press.runtime.json` remain untouched. Optional `seed_missing_templates: true` appends only template slugs not already present on the site.

---

## 3. Expanded 32-Theme Multi-Genre Marketplace Library (4 Themes per Category)

| Category | Flagship & Specialized Themes | Covered Genres & Target Professions |
|---|---|---|
| Personal & Portfolio | `atelier-folio`, `prism-creator`, `vita-scholastica`, `scriptum-resume` | Architectural Portfolio, Creator Bio Hub, Academic CV, Executive Resume/CV |
| Small Business | `harbor-craft`, `bistro-vermeil`, `solstice-wellness`, `vetro-auto-craft` | Local Business, Fine Dining/Bakery, Wellness Clinics, Automotive & Restorers |
| Professional Services | `lexicon-counsel`, `meridian-capital`, `keystone-realty`, `aegis-medical` | Legal & Advisory, Venture Capital, Real Estate, Healthcare & Medical Clinics |
| Creative Studio & Artists | `kinetic-monolith`, `nordic-forma`, `cine-noir`, `prisma-gallery` | Creative Studio Bento, Architecture Practice, Film Production, Contemporary Art Gallery |
| Product Landing | `velocity-launch`, `terminal-forge`, `pulse-fintech`, `circuit-hardware` | SaaS Launches, Developer Docs/SDKs, Fintech/Consumer Apps, Consumer Hardware Flagships |
| Editorial & Publishing | `broadsheet-gazette`, `signal-dispatch`, `nocturne-review`, `folio-cookbook` | Editorial Broadsheet, Newsletter Digests, Cultural Zines, Culinary & Recipe Monographs |
| Community & Organization | `commons-civic`, `symposium-summit`, `guild-academy`, `agora-foundation` | Civic Collectives, Conferences & Summits, Cohort Academies, Climate & Philanthropy Funds |
| Independent Storefront | `mercantile-vitrine`, `botanica-apothecary`, `chronos-atelier`, `kinto-ceramics` | Artisan Merchandise, D2C Skincare/Botanicals, Horology/Luxury Drops, Ceramics & Homeware |

Each theme includes structured `ThemeMarketplaceMeta` (`genre`, `professions`, `industry_verticals`, `collection_badges`, `use_cases`, `featured_highlights`, `ideal_team_size`, `release_notes`, and live-computed `contrast_ratio_milli`) across **10 curated collections** served by `GET /v1/cms/themes/marketplace`.

---

## 4. Marketplace URL Schema, Dedicated Pages, Community Reviews & Live Preview UX

- **Dedicated URL-Addressed Marketplace Routes ([`routes.ts`](../frontend/src/lib/routes.ts), [`ThemeMarketplaceRoutes.tsx`](../frontend/src/components/marketplace/ThemeMarketplaceRoutes.tsx))**:
  - `/themes` ([`ThemesMarketplacePage.tsx`](../frontend/src/components/marketplace/ThemesMarketplacePage.tsx)): Hero discovery search, **10 curated collections** ribbon, Saved Favorites filter (`?favorites=1`), multi-facet dropdowns & category chips, Compare tray, URL-synced pagination (`?page=&per_page=`), and community rating/like/favorite badges.
  - `/themes/collections/:collectionId?` ([`ThemeCollectionsPage.tsx`](../frontend/src/components/marketplace/ThemeCollectionsPage.tsx)): Showcase of all 10 curated collections, 32 genres, and matched professions.
  - `/themes/:themeId/:tab?` ([`ThemeDetailPage.tsx`](../frontend/src/components/marketplace/ThemeDetailPage.tsx), [`ThemeReviewThread.tsx`](../frontend/src/components/marketplace/ThemeReviewThread.tsx)): Full marketplace theme presentation with color/layout specs, direct site-apply selector, 5-star histogram, Like/Dislike/Favorite controls, star reviews, threaded comments & replies, helpful toggles, and ML-recommended similar themes.
  - `/themes/:themeId/preview` ([`ThemeFullPreviewPage.tsx`](../frontend/src/components/marketplace/ThemeFullPreviewPage.tsx)): Distraction-free full-viewport sandboxed demo supporting `?page=`, Desktop/Tablet/Mobile viewport toggles, interactive page switching across SSR and offline HTML previews, and 1-click site overlay preview.
- **Studio Workspace Integration**: Inside CMS Studio's `Themes` tab ([`CmsThemeGallery.tsx`](../frontend/src/components/workspace/CmsThemeGallery.tsx), [`CmsThemeGalleryCard.tsx`](../frontend/src/components/workspace/CmsThemeGalleryCard.tsx), [`CmsThemePreviewModal.tsx`](../frontend/src/components/workspace/CmsThemePreviewModal.tsx), [`CmsThemeCompareModal.tsx`](../frontend/src/components/workspace/CmsThemeCompareModal.tsx)), owners filter paginated themes, sort by Top Rated / Most Liked, toggle likes/favorites inline, compare themes side by side, or jump straight into `/themes/:themeId` and `/themes/:themeId/preview`.
- **Zenith UX Bespoke Artwork, Interactive Specimens & Navigation Ergonomics ([`cms-theme-artwork.ts`](../frontend/src/lib/cms-theme-artwork.ts), [`cms-theme-preview-styles.ts`](../frontend/src/lib/cms-theme-preview-styles.ts), [`ThemeMiniSpecimen.tsx`](../frontend/src/components/marketplace/ThemeMiniSpecimen.tsx))**:
  - Replaced grey skeleton wireframe blocks across thumbnails and split feature panels with deterministic **category/genre-tailored inline SVG visual plates** across 8 visual archetypes (`architecture`, `botanical`, `culinary`, `hardware`, `telemetry`, `editorial`, `lookbook`, `civic`), custom brand monogram marks, alternating surface bands, editorial drop-caps, and layered showcase depth in both the interactive frontend preview and zero-`<script>` Rust SSR rendering ([`cms_renderer_sections.rs`](../src/ui/cms_renderer_sections.rs), [`cms_theme_css.rs`](../src/ui/cms_theme_css.rs)).
  - Embedded scoped interactive preview controls (`Monthly` / `Annual · Save 20%` live pricing switch, specimen `Visual` / `Routes` tabs, gallery series filters, FAQ expand/collapse all) plus a dual **Interactive / Static SSR** engine toggle in [`ThemeFullPreviewPage.tsx`](../frontend/src/components/marketplace/ThemeFullPreviewPage.tsx), `/` keyboard quick-search focus inspired by Linear/Raycast search ergonomics, and explicit toast error recovery inspired by Stripe/Vercel feedback patterns.
- **Zenith UX End-to-End Theme Styling, Application & Studio Parity ([`cms_theme_overlay.rs`](../src/core/cms_theme_overlay.rs), [`press_bridge_themes.rs`](../src/infrastructure/press_bridge_themes.rs), [`cms_bio_renderer.rs`](../src/ui/cms_bio_renderer.rs), [`cms_portal_renderer.rs`](../src/ui/cms_portal_renderer.rs), [`micro-cms-presets.ts`](../frontend/src/lib/micro-cms-presets.ts), [`tsx-preview.ts`](../frontend/src/lib/tsx-preview.ts), [`cms-app-sections-source.ts`](../frontend/src/lib/cms-app-sections-source.ts), [`cms-app-source.ts`](../frontend/src/lib/cms-app-source.ts), [`workspace-theme-ops.ts`](../frontend/src/lib/workspace-theme-ops.ts), [`CmsThemeTokenControls.tsx`](../frontend/src/components/workspace/CmsThemeTokenControls.tsx), [`ThemeSiteContextBar.tsx`](../frontend/src/components/marketplace/ThemeSiteContextBar.tsx))**:
  - Eliminated split-brain appearance across backend `/theme/apply`, Studio `Customize`, `/bio`, `/portal`, and sandboxed React SPAs: `serialize_theme_overlay_files` (`src/core/cms_theme_overlay.rs`) now emits complete TypeScript interfaces and full `--cms-*` / `.cms-shell` / `.cms-hero*` / `.cms-band*` / `.cms-price-featured` stylesheet rules; `cms_bio_renderer.rs` and `cms_portal_renderer.rs` resolve active `SiteAppearance` tokens rather than static fallback hexes; and `sync_binding_from_micro_files` cleanly synchronizes visual token edits (`layout`, `surface`, `font`, `radius`, `density`, `headerStyle`, `footerStyle`, and `customPalette` fields) back into `theme_binding.overrides` on `POST /v1/cms/apps/:app_id/micro`.
  - Upgraded the generated React client SPA (`cms-app-source.ts`, `cms-app-sections-source.ts`, `micro-cms-presets.ts`, `tsx-preview.ts`) with proper SVG XMLNS creation (`document.createElementNS`), 3 hero architectures (`split_asymmetric`, `aurora_spotlight`, `masthead_rule`) with archetype SVG artworks, interactive Annual/Monthly pricing toggle, gallery series filtering, FAQ expand/collapse all, and `applyMicroThemePatch` preventing stale `customPalette`/`bodyFont`/`radiusCardPx` fields from shadowing user edits (drawn from Webflow/Shopify Theme Store live token customization, Figma/Linear token override semantics, and Stripe/Vercel visual diff/checkpoint patterns).
  - Connected Studio & Marketplace workflows end-to-end: Studio's `Customize` panel now includes live WCAG 2.1 contrast calculation (`computeContrastRatioMilli`) with 1-click Auto-Fix Contrast, custom hex color pickers, hero/header/footer chrome selectors, and `"Reset to Theme Defaults"`; Marketplace routes embed `ThemeSiteContextBar` (`Target Site` switcher, `"Active on Site"` card badges, 1-click `Apply` / cold-start `Start Site`, 2–3 theme comparison with wireframe mini specimens, virtual local overlay preview in simulation mode, and `⌘K` direct theme search).
- **Community Persistence & Security (`0011_cms_theme_marketplace_community.sql`)**: R2-backed [`cms_theme_community.rs`](../src/infrastructure/cms_theme_community.rs) and [`cms_theme_community_api.rs`](../src/ui/cms_theme_community_api.rs) enforce redaction via `DeterministicSecretRedactor`, auth gating on `/v1/cms/themes/favorites` and mutating routes, author-only comment deletion (`403 Forbidden`), and cross-tenant isolation (`404 Not Found`) on tenant custom themes.

---

## 5. Traditional Machine Learning Evaluation

Consistent with Commission 20 §7, all discovery intelligence uses **deterministic statistical and conventional ML methods** inside pure `DOMAIN` Rust modules (`0% I/O`, zero LLM/agent orchestration overhead):

1. **18-Dimensional Feature Embedding (`extract_theme_features`)**: Maps every `ThemeManifest` into $[0, 1]^{18}$ covering WCAG background luminance, contrast ratio, HSL accent hue $(\cos\theta, \sin\theta)$, saturation, RGB warmth, serif/mono flags, modular scale ratio, density, corner radius, border weight, one-hot layout family, and component richness.
2. **Visual-Style Clustering (`cluster_themes_kmeans`)**: Deterministic farthest-point ($k$-means++) seeded Lloyd clustering using cosine distance $(1 - \cos(a,b))$. Across the 8 builtin themes ($k = 3$), clustering discovers distinct visual families (*Warm Archival & Tactile*, *Crisp Light & Structured*, and *Noir & High-Contrast*) with a positive mean silhouette score verified by automated unit and API tests.
3. **Similarity Discovery & Hybrid Recommendation (`recommend_themes`)**: Combines (a) linear dot-product content profiling (`profile_site_content` scanning page count, prose length, commerce/pricing, technical/docs, portfolio/gallery, and bio-link signals without mutating copy), (b) cosine similarity against `similar_to_theme_id`, and (c) **Empirical Bayes Beta-Binomial conversion smoothing** $\hat{p}_i = \frac{2 + \text{applies}_i}{6 + \text{previews}_i + \text{rollbacks}_i}$ updated from `ICmsThemeRegistry` telemetry.

---

## 6. Verification Evidence

Full verification results covering Rust unit/integration suites (`cms_c20_themes`), Cloudflare Worker RBAC (`worker-c20-themes.test.mjs`), Studio Frontend unit/build tests (`c20-themes.test.ts`), Clippy (`-D warnings`), strict Joyzoning audit, and `docs:check` are recorded in [`../VALIDATION_REPORT.md`](../VALIDATION_REPORT.md).
