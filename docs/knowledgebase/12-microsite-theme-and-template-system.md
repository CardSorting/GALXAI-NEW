<!-- [LAYER: UI] -->
# KB-12: Microsite Theme & Template System

This article documents the **Microsite Theme & Template System** implemented across GALXAI's `DOMAIN`, `INFRASTRUCTURE`, `CORE`, `UI`, Studio Frontend, and Cloudflare Edge layers.

## 1. Architecture Overview

| Responsibility | Module / Artifact | Description |
|---|---|---|
| Schema, Tokens, Validation, Migration & Builtin Catalog | [`src/domain/cms/themes/`](../../src/domain/cms/themes/mod.rs) | `ThemeManifest`, `ThemeMarketplaceMeta` (`featured_highlights`, `ideal_team_size`, `release_notes`), `ThemeCommunitySummary`, `ThemeReviewRecord`, `ThemeVoteKind`, WCAG AA + CSS safety checks, and **32 builtin themes** (`catalog_a.rs`–`catalog_h.rs`) |
| Marketplace Collections, Facets & Filtering | [`marketplace.rs`](../../src/domain/cms/themes/marketplace.rs) | 10 curated collections (`ThemeMarketplaceOverview`), live profession/genre/surface/layout/component facet counts (`ThemeFacetBucket`), multi-facet + favorites filtering, pagination (`ThemePaginationMeta`), & sorting (`featured`, `popular`, `top_rated`, `most_liked`, `contrast_desc`, `templates_desc`, `newest`, `name_asc`) |
| Conventional ML Clustering & Ranking | [`ml.rs`](../../src/domain/cms/themes/ml.rs), [`ml_recommend.rs`](../../src/domain/cms/themes/ml_recommend.rs) | 18-D feature vectors, cosine $k$-means++ style clustering, content/genre/profession profiling, Empirical Bayes Beta-Binomial conversion scoring |
| Registry, Community Ledger & Coherent Commit | [`src/domain/interfaces/cms_themes.rs`](../../src/domain/interfaces/cms_themes.rs), [`cms_theme_store.rs`](../../src/infrastructure/cms_theme_store.rs), [`cms_theme_community.rs`](../../src/infrastructure/cms_theme_community.rs), [`press_bridge_themes.rs`](../../src/infrastructure/press_bridge_themes.rs) | `ICmsThemeRegistry`, R2-persisted custom theme versions, likes/dislikes, bookmarks, star reviews, replies, atomic content-preserving commits + CAS bundle refresh |
| Core Orchestration | [`src/core/cms_themes.rs`](../../src/core/cms_themes.rs), [`src/core/cms_theme_marketplace.rs`](../../src/core/cms_theme_marketplace.rs) | Resolve state, standalone/in-place preview, apply with rollback checkpoint, token overrides, rollback, paginated marketplace & community orchestration |
| SSR Rendering & HTTP API | [`cms_theme_css.rs`](../../src/ui/cms_theme_css.rs), [`cms_theme_api.rs`](../../src/ui/cms_theme_api.rs), [`cms_theme_community_api.rs`](../../src/ui/cms_theme_community_api.rs), [`cms_renderer.rs`](../../src/ui/cms_renderer.rs) | CSS variable emission across 8 layouts, multi-page standalone theme preview navigation, `/v1/cms/themes*` marketplace + community endpoints & `/v1/cms/apps/:id/theme*` |
| Marketplace Pages & Studio UX | [`frontend/src/lib/cms-theme-catalog.ts`](../../frontend/src/lib/cms-theme-catalog.ts) (`{types,data,extra,extra2}`), [`routes.ts`](../../frontend/src/lib/routes.ts), [`frontend/src/components/marketplace/`](../../frontend/src/components/marketplace/ThemesMarketplacePage.tsx), [`frontend/src/components/workspace/CmsThemeGallery.tsx`](../../frontend/src/components/workspace/CmsThemeGallery.tsx) | Dedicated URL schema (`/themes`, `/themes/collections/:id?`, `/themes/:id/:tab?`, `/themes/:id/preview`), 10 collections, pagination, Likes/Dislikes, Favorites, 5★ Reviews, Threaded Comments & Studio gallery integration |
| Edge RBAC & D1 Migrations | [`0010_cms_themes_and_bindings.sql`](../../cloudflare/migrations/0010_cms_themes_and_bindings.sql), [`0011_cms_theme_marketplace_community.sql`](../../cloudflare/migrations/0011_cms_theme_marketplace_community.sql), [`worker_auth.ts`](../../cloudflare/src/worker_auth.ts) | D1 JSON-validated theme + community reaction/favorite/review tables and dual-plane public vs authenticated RBAC parity |

## 2. Builtin 32-Theme Multi-Genre Library (4 Themes per Category)

| `theme_id` | Category | Genre & Target Professions | Layout Mode | Surface & Accent |
|---|---|---|---|---|
| `atelier-folio` | `personal_portfolio` | Architectural Portfolio — Designers, Systems Engineers, Writers | `split_hero` | Warm archival paper, indigo |
| `prism-creator` | `personal_portfolio` | Creator Bio Hub — Podcasters, Musicians, Creators, Streamers | `studio_bento` | Midnight dark, electric violet |
| `vita-scholastica` | `personal_portfolio` | Academic CV — Professors, Researchers, Physicians, Authors | `editorial` | Scholarly daylight, indigo serif |
| `harbor-craft` | `small_business` | Local Business — Workshops, Home Services, Cafes, Clinics | `showcase` | Alabaster light, emerald |
| `bistro-vermeil` | `small_business` | Restaurant & Hospitality — Fine Dining, Wine Bars, Bakeries | `split_hero` | Warm parchment, amber serif |
| `solstice-wellness` | `small_business` | Wellness Clinic — Yoga/Pilates, Spas, Holistic Clinics | `garden` | Botanical daylight, pill emerald |
| `lexicon-counsel` | `professional_services` | Legal & Advisory — Law Firms, Consultants, Accounting | `docs` | Crisp slate, authoritative navy |
| `meridian-capital` | `professional_services` | Financial Firm — Venture Capital, Wealth Advisors, PE | `split_hero` | Slate navy dark, amber serif |
| `keystone-realty` | `professional_services` | Real Estate — Brokerages, Developments, Interior Staging | `showcase` | Warm stone paper, bronze |
| `kinetic-monolith` | `creative_studio` | Creative Studio — Directors, Artists, Record Labels | `studio_bento` | Obsidian dark, crimson/mono |
| `nordic-forma` | `creative_studio` | Architecture Practice — Architects, Industrial Designers | `split_hero` | Drafting paper, Swiss indigo |
| `cine-noir` | `creative_studio` | Film & Photography — Film Houses, Cinematographers | `showcase` | Darkroom charcoal, amber |
| `velocity-launch` | `product_landing` | SaaS Launch — SaaS, AI Products, Hardware, Dev Tools | `showcase` | Cosmos dark, aurora sky/indigo |
| `terminal-forge` | `product_landing` | Developer Docs — OSS Maintainers, API Platforms, SDKs | `docs` | Graphite dark, emerald mono |
| `pulse-fintech` | `product_landing` | Fintech & Apps — Fintech, Consumer SaaS, Digital Health | `split_hero` | Bright electric light, pill violet |
| `broadsheet-gazette` | `editorial_publishing` | Editorial Broadsheet — Magazines, Publishers, Columnists | `magazine` | Newsprint paper, vermilion serif |
| `signal-dispatch` | `editorial_publishing` | Newsletter Digest — Journalists, Industry Analysts | `editorial` | Daylight slate, serif/sans |
| `nocturne-review` | `editorial_publishing` | Cultural Zine — Art Critics, Literary Journals, Collectives | `magazine` | Ink obsidian dark, amber serif |
| `commons-civic` | `community_org` | Civic Collective — Nonprofits, Research Gardens, OSS Groups | `garden` | Stone-mint light, civic teal |
| `symposium-summit` | `community_org` | Conference & Events — Tech Summits, Festivals, Hackathons | `studio_bento` | Stage dark, bold violet |
| `guild-academy` | `community_org` | Cohort Academy — Bootcamps, Courses, University Labs | `docs` | Warm parchment, cobalt indigo |
| `mercantile-vitrine` | `independent_storefront` | Artisan Merchandise — Makers, Bookshops, Apparel, Roasters | `storefront_grid` | Gallery paper, espresso amber |
| `botanica-apothecary` | `independent_storefront` | D2C Beauty — Skincare, Botanical Teas, Organic Goods | `storefront_grid` | Botanical mist light, forest green |
| `chronos-atelier` | `independent_storefront` | Luxury Drops — Horology, Audio Hardware, Collector Drops | `storefront_grid` | Obsidian velvet, burnished amber |
| `scriptum-resume` | `personal_portfolio` | Executive Resume & CV — Principals, Executives, Advisors | `editorial` | Archival paper, serif indigo |
| `vetro-auto-craft` | `small_business` | Automotive Workshop — Custom Restorers, Fabricators | `showcase` | Obsidian dark, amber monospace |
| `aegis-medical` | `professional_services` | Medical Practice — Physicians, Dental, Orthopedics | `docs` | Clinical teal daylight, pill sans |
| `prisma-gallery` | `creative_studio` | Contemporary Art Gallery — Galleries, Curators, Sculptors | `studio_bento` | White-cube light, rose serif |
| `circuit-hardware` | `product_landing` | Consumer Hardware Flagship — Electronics, Audio, Robotics | `split_hero` | Anodized dark, electric blue |
| `folio-cookbook` | `editorial_publishing` | Culinary & Recipe Monograph — Food Press, Bakeries, Wineries | `magazine` | Warm linen paper, amber serif |
| `agora-foundation` | `community_org` | Civic & Climate Fund — Foundations, Policy, Museum Trusts | `garden` | Botanical daylight, civic emerald |
| `kinto-ceramics` | `independent_storefront` | Ceramics & Homeware — Potters, Showrooms, Lighting | `storefront_grid` | Stoneware paper, rose-amber craft |

## 3. HTTP Endpoints & URL Schema

### Frontend Marketplace Routes ([`routes.ts`](../../frontend/src/lib/routes.ts))

- `/themes?collection=&category=&genre=&profession=&surface=&layout=&font=&component=&sort=&q=&page=&per_page=&favorites=1`: Paginated Marketplace Directory.
- `/themes/collections` and `/themes/collections/:collectionId`: Curated Collections, 32 Genres & Professions directory.
- `/themes/:themeId` and `/themes/:themeId/:tab` (`overview|pages|reviews|versions`): Dedicated Theme Presentation, Specs, Site Apply, 5★ Histogram & Threaded Discussion page.
- `/themes/:themeId/preview?page=&viewport=desktop|tablet|mobile&mode=demo|site&app=&lang=`: Full-viewport sandboxed live preview with multi-page switcher.

### Public Theme Discovery, Marketplace & ML Endpoints (Method-Aware RBAC)

- `GET /v1/cms/themes?category=&surface=&layout=&font=&genre=&profession=&collection=&component=&style=&sort=&q=&favorites_only=&page=&per_page=`: Lists, filters, sorts (`featured`, `popular`, `top_rated`, `most_liked`, `contrast_desc`, `templates_desc`, `newest`, `name_asc`), and paginates themes alongside `pagination` and `community_summaries`.
- `GET /v1/cms/themes/marketplace`: Returns `ThemeMarketplaceOverview` with 10 curated collections (`staff_picks`, `commerce_and_saas`, `editorial_and_newsletters`, `hospitality_clinics_firms`, `portfolios_creators_studios`, `docs_events_academies`, `minimalist_paper_craft`, `dark_mode_flagships`, `community_civic_impact`, `highest_wcag_contrast`), featured theme IDs, and live facet counts across 32 themes.
- `GET /v1/cms/themes/:theme_id?version=`: Fetches a theme manifest and available SemVer versions.
- `GET /v1/cms/themes/:theme_id/community`: Returns `ThemeCommunityDetail` (`summary`, sorted `reviews`, and ML `similar_theme_ids`).
- `GET /v1/cms/themes/:theme_id/preview?page=&lang=&version=`: Renders standalone responsive zero-script SSR HTML with multi-page `/v1/cms/themes/:theme_id/preview?page=...` navigation links.
- `GET /v1/cms/themes/clusters?k=3`: Returns deterministic cosine $k$-means++ style clusters and mean silhouette score.
- `POST /v1/cms/themes/recommend`: Ranks themes using site content profile, `preferred_category`, `preferred_genre`, `preferred_profession`, cosine similarity (`similar_to_theme_id`), and Empirical Bayes conversion rates.

### Authenticated Community, Favorites, Authoring & Site Lifecycle Endpoints

- `GET /v1/cms/themes/favorites` (`accounts:read`): Lists the caller tenant's saved favorite theme IDs and resolved manifests.
- `POST /v1/cms/themes/:theme_id/reaction` (`accounts:write`): Sets or clears the caller's `like | dislike | none` vote.
- `POST /v1/cms/themes/:theme_id/favorite` (`accounts:write`): Bookmarks or unbookmarks a theme.
- `POST /v1/cms/themes/:theme_id/comments` (`accounts:write`): Posts a verified 1–5★ review, standalone comment, or threaded reply (`parent_comment_id`).
- `POST /v1/cms/themes/:theme_id/comments/:comment_id/helpful` (`accounts:write`): Toggles a helpful vote on a review or comment.
- `DELETE /v1/cms/themes/:theme_id/comments/:comment_id` (`accounts:write`): Author-only deletion removing the comment and child replies.

- `POST /v1/cms/themes` (`accounts:write`): Validates and registers a tenant-scoped custom theme version (cannot overwrite builtin IDs; isolated per tenant).
- `GET /v1/cms/apps/:app_id/theme` (`accounts:read`): Resolves the active `SiteThemeBinding`, effective `ThemeManifest`, compatibility status, and available SemVer upgrade.
- `POST /v1/cms/apps/:app_id/theme/preview` (`accounts:read`): Renders the site's **actual** user pages under a candidate theme + overrides in memory without writing to R2 or mutating site state.
- `POST /v1/cms/apps/:app_id/theme/apply` (`accounts:write` + C19 liveness check): Captures a `SiteThemeSnapshot` in `rollback_history`, validates overrides, preserves 100% of existing pages (optionally appending missing template slugs only if `seed_missing_templates: true`), refreshes `src/micro/pages.ts`, `src/styles.css`, and published CAS bundle.
- `PATCH /v1/cms/apps/:app_id/theme/overrides` (`accounts:write`): Applies validated overridable token customizations.
- `POST /v1/cms/apps/:app_id/theme/rollback` (`accounts:write`): Restores a prior `SiteThemeSnapshot` while keeping interim user page edits intact.

## 4. Extending the Theme Ecosystem

1. **Tenant Custom Themes**: Submit a schema-v1 `ThemeManifest` JSON document to `POST /v1/cms/themes` with a unique `theme_id` and SemVer `version`. Upgrading later with `1.1.0` preserves existing site overrides when `preserve_overrides: true`.
2. **New Reusable Section Components**: Both Rust SSR ([`cms_renderer_sections.rs`](../../src/ui/cms_renderer_sections.rs)) and generated SPAs ([`cms-app-chrome.ts`](../../frontend/src/lib/cms-app-chrome.ts)) render `stats`, `cards`, `faq`, `cta`, `links`, `testimonials`, `timeline`, `gallery`, `pricing_tiers`, and `feature_split`.
