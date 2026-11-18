<!-- [LAYER: UI] -->
# ADR-0010: Hybrid JSON Theme & Template Architecture

- **Status**: Accepted
- **Date**: 2026-11-17
- **Deciders**: GALXAI Platform Architecture & CMS Engineering
- **Related work**: [`commission-20.md`](../../commission-20.md), [`spec/06-MICROSITE-THEME-AND-TEMPLATE-SPEC.md`](../../spec/06-MICROSITE-THEME-AND-TEMPLATE-SPEC.md), [`docs/COMMISSION-20-THEME-SYSTEM-REPORT.md`](../COMMISSION-20-THEME-SYSTEM-REPORT.md)

## Status

Accepted and implemented across `DOMAIN`, `INFRASTRUCTURE`, `CORE`, `UI`, Studio Frontend, and Cloudflare D1/Worker edge contracts.

## Context

Prior to Commission 20, microsite presentation consisted of an untyped `MICRO_THEME` literal embedded inside each app's `src/micro/pages.ts` file with only 5 inline presets (`DESIGN_PRESETS`), limited section primitives, no theme versioning, no non-destructive live preview against existing content, no rollback checkpoint history, and no theme discovery/recommendation experience.

Meanwhile, GALXAI runs across multiple deployment modes: in-memory test harnesses, single-node disk storage (`--local`), Redis multi-replica clusters, and Cloudflare Workers/D1/R2/Durable Objects — without external SQLite dependencies (`rusqlite`/`sqlx`) inside the Rust core binary.

## Decision

Adopt a **hybrid structured JSON + indexed metadata architecture** built directly on existing GALXAI primitives:

1. **Canonical Versioned JSON Manifest (`ThemeManifest` schema v1)**:
   - Builtin platform themes (8 visually distinct themes across 8 categories) live as pure validated domain objects in [`src/domain/cms/themes/`](../../src/domain/cms/themes/mod.rs).
   - Tenant-created/customized themes persist as versioned JSON documents in `R2ObjectStore` (`tenants/{tenant_id}/cms/themes/{theme_id}/{version}.json` + `index.json`) via [`CmsThemeStore`](../../src/infrastructure/cms_theme_store.rs).
2. **Per-Site Presentation Binding (`SiteThemeBinding`) + Backward-Compatible Dual Sync**:
   - Each `CmsAppRecord` carries an optional `theme_binding: SiteThemeBinding` (`theme_id`, `theme_version`, `schema_version`, `overrides`, `applied_at`, bounded `rollback_history`), strictly separated from `app.pages` and `press.runtime.json`.
   - Theme application and override updates synchronize `MICRO_THEME` in `src/micro/pages.ts` and `--cms-*` variables in `src/styles.css` so Rust SSR (`/preview`, `/bio`, `/portal`, `<slug>.galx.ai`), CAS publish bundles, and Studio's sandboxed React SPA preview remain deterministic and 100% backward-compatible with legacy sites (`theme_binding: None`).
3. **Edge D1 Schema Mirror (`0010_cms_themes_and_bindings.sql`)**:
   - Normalized lookup columns (`theme_id`, `version`, `category`, `surface_mode`, `layout_mode`, `owner_tenant_id`) paired with `CHECK (json_valid(theme_json))` and `CHECK (json_valid(overrides_json))` support fast edge filtering without exploding dozens of relational join tables for nested responsive tokens, component specs, and templates.

### Options considered

- **Purely Normalized Relational Tables**: Every palette color, font stack, breakpoint, component spec, and page template split across 8+ SQL tables. Rejected because schema evolution of visual tokens would require heavy migrations and adding SQLite drivers to the Rust crate would break GALXAI's zero-SQL-driver `R2ObjectStore` + `CoherenceCoordinator` persistence model.
- **Unstructured Blob Only (No Metadata Extraction / No `SiteThemeBinding`)**: Continuing to stuff unstructured fields solely inside `src/micro/pages.ts`. Rejected because it prevents SemVer upgrade checks, rollback history, overridable-field enforcement, and indexed category/style queries.
- **Standalone Microservice**: Rejected per Commission 20 §8; `HeavensFabric` and `Heav3nsPressBridge` already provide multi-tenant locking, CAS bundles, and three-boundary isolation.

## Consequences

### Positive

- Content (`app.pages`) and presentation (`theme_binding`) are decoupled cleanly; switching themes never clobbers copy, translations, or Link-in-Bio links.
- Zero new Cargo or npm dependencies added; `--local`, Redis, in-memory tests, and Cloudflare deployments use identical contracts.
- Builtin + tenant theme schemas enforce WCAG AA contrast (`>= 4.5:1`), CSS-injection safety, and SemVer compatibility at validation boundaries.

### Negative / trade-offs

- Dual-syncing `theme_binding` into `src/micro/pages.ts` requires keeping `serialize_theme_overlay_files` (`src/core/cms_themes.rs`) and `manifestToMicroThemeConfig` (`frontend/src/lib/cms-theme-catalog.ts`) aligned when adding future token fields.
- Live Cloudflare D1 writes to `0010_cms_themes_and_bindings.sql` require running Wrangler D1 migrations in deployed Cloudflare environments.

## Verification

- Domain validation, WCAG AA, v0->v1 migration, and ML clustering/ranking unit tests in [`src/domain/cms/themes/mod.rs`](../../src/domain/cms/themes/mod.rs).
- Full end-to-end Rust integration suite in [`tests/cms_mods/cms_c20_themes.rs`](../../tests/cms_mods/cms_c20_themes.rs).
- Edge RBAC tests in [`cloudflare/tests/worker-c20-themes.test.mjs`](../../cloudflare/tests/worker-c20-themes.test.mjs) and Studio tests in [`frontend/tests/c20-themes.test.ts`](../../frontend/tests/c20-themes.test.ts).
