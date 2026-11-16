<!-- [LAYER: UI] -->

# KB-07: CMS Link-in-Bio, QR, NFC & Zero-Maintenance Analytics

Every published **HEAV3NS-PRESS** / **HEAV3NS-MICRO** CMS site supports a zero-maintenance **Link-in-Bio** profile (`/bio`), per-link & page **dynamic QR codes** (`/qr.svg` + PNG export), **Web NFC** tag programming/verification (`NDEFReader`), **vCard 3.0** contact export (`/contact.vcf`), and **separate Visitor & Channel Analytics** (`/admin` and `/analytics/:appId`).

---

## 1. Zone Ownership & Modules

| Layer | Module(s) | Responsibility |
| :--- | :--- | :--- |
| `DOMAIN` | [`src/domain/cms/analytics.rs`](../../src/domain/cms/analytics.rs), [`src/domain/cms/i18n.rs`](../../src/domain/cms/i18n.rs), [`src/domain/interfaces/mod.rs`](../../src/domain/interfaces/mod.rs) | Pure 0% I/O `CmsSiteAnalytics`, `DailyVisitBucket`, `BioLinkRef`, `sanitize_external_url`, `normalize_share_channel`, `extract_bio_links_from_pages`, `extract_bio_profile`, 19-locale `SUPPORTED_CMS_LOCALES` + `negotiate_cms_locale` + RTL (`ar`) catalog, and `ICmsBridge` analytics ports. |
| `PLUMBING` | [`src/plumbing/qr.rs`](../../src/plumbing/qr.rs) | Zero-dependency ISO/IEC 18004 Byte-mode QR SVG encoder (Versions 1–14 ECC-M, up to 361 bytes) with `shape-rendering="crispEdges"` and `64..=1024` pixel bounds. |
| `INFRASTRUCTURE` | [`src/infrastructure/cms_analytics.rs`](../../src/infrastructure/cms_analytics.rs), [`src/infrastructure/press_bridge.rs`](../../src/infrastructure/press_bridge.rs) | R2-backed `CmsAnalyticsStore` (`cms/analytics/{slug}.json`) with bounded `visitor_hashes` (10,000), `daily_visits` (30 days), and `referrer_counts` (100 hosts, overflow folded to `other`). |
| `UI` (Rust) | [`src/ui/cms_bio_renderer.rs`](../../src/ui/cms_bio_renderer.rs), [`src/ui/cms_api.rs`](../../src/ui/cms_api.rs), [`src/ui/cms_renderer.rs`](../../src/ui/cms_renderer.rs) | Theme-matched SSR `/bio` page, `/admin` analytics dashboard, `/go/:link_id` validated redirect, `/qr.svg` ETag-cached endpoint, and `/contact.vcf` vCard 3.0 export. |
| `UI` (Frontend) | [`frontend/src/lib/cms-bio.ts`](../../frontend/src/lib/cms-bio.ts), [`frontend/src/lib/qr-svg.ts`](../../frontend/src/lib/qr-svg.ts), [`frontend/src/components/workspace/BioQrModal.tsx`](../../frontend/src/components/workspace/BioQrModal.tsx), [`frontend/src/components/workspace/CmsAnalyticsPage.tsx`](../../frontend/src/components/workspace/CmsAnalyticsPage.tsx) | Natural-language chat link updates (`parseBioChatIntent`), client-side QR SVG/PNG rendering, Web NFC modal, Studio section editor integration, and React `/analytics/:appId` dashboard. |

---

## 2. HTTP Endpoints & Caching Semantics

| Endpoint | Auth | Caching | Behavior |
| :--- | :--- | :--- | :--- |
| `GET /v1/cms/sites/:slug/bio` | Visibility-checked | `Cache-Control: no-store` | Renders Linktree-style Bio page matching `MICRO_THEME` with `<html lang dir>` localization via `?lang=` or `Accept-Language`. Accepts optional `?via=qr|nfc`; records `bio_visits` and `channel_counts`. |
| `GET /v1/cms/sites/:slug/go/:link_id` | Public (published site) | `Cache-Control: no-store` | Validates `link_id` against the site's `links` sections (`404` if missing/unsafe — never an open redirect), increments `link_clicks` and `channel_counts`, and returns `302 Found`. |
| `GET /v1/cms/sites/:slug/qr.svg` | Visibility-checked | `public, max-age=60`, `ETag`, `Vary: Host, X-Forwarded-Host, X-Forwarded-Proto` | Generates crisp vector QR SVG for `/bio` or `?link=<link_id>`. Passing `&mode=tracked` encodes `?via=qr` for scan attribution; returns `304 Not Modified` on matching `If-None-Match`. |
| `GET /v1/cms/sites/:slug/contact.vcf` | Visibility-checked | Attachment download | Generates vCard 3.0 (`FN`, `NICKNAME`, `NOTE`, `EMAIL`, `URL;TYPE=<platform>:...`) with CRLF injection stripping and host-header validation. |
| `GET /v1/cms/sites/:slug/admin` | Visibility-checked | `Cache-Control: no-store` | Separate SSR Admin Analytics dashboard showing Total Visits, Unique Visitors, Bio Views, Link Clicks (CTR %), Share Channels (`QR Scans`, `NFC Taps`, `Direct Web`), Daily Traffic, and Page Views. |
| `GET /v1/cms/apps/:app_id/analytics` | Tenant Bearer | `Cache-Control: no-store` | JSON `CmsSiteAnalytics` payload consumed by the Studio `/analytics/:appId` route (`CmsAnalyticsPage`). |

---

## 3. Chat-Driven Dynamic Link Updates

In the workspace builder chat ([`frontend/src/lib/app-builder.ts`](../../frontend/src/lib/app-builder.ts)), `parseBioChatIntent` updates `src/micro/pages.ts` and syncs via `applyMicroUpdate`:
- Create/enable Link-in-Bio: `"create a link in bio page"`, `"make a linktree clone"`
- Add/update accounts: `"add instagram @aurora, github aurora-ai, youtube @aurora_tv"`, `"add link Portfolio https://aurora.design"`
- Update profile metadata: `"set bio handle @aurora_studio"`, `"set bio headline to Building local AI"`
- Remove accounts: `"remove github from bio"`

---

## 4. In-Person QR & NFC Security / Resilience Guarantees

- **Zero External QR Requests**: Both [`src/plumbing/qr.rs`](../../src/plumbing/qr.rs) and [`frontend/src/lib/qr-svg.ts`](../../frontend/src/lib/qr-svg.ts) encode QR matrices locally with zero third-party API calls.
- **No Open Redirects**: `/go/:link_id` resolves only validated (`https://`, `http://`, `mailto:`) URLs stored on that published site's `links` sections.
- **Host Header & Channel Hygiene**: `request_origin` validates `X-Forwarded-Host`/`Host` against `[A-Za-z0-9.\-:[\]]` (rejecting `..` and leading `.`/`-`/`:`). `normalize_share_channel` strictly buckets `?via=` into `qr`, `nfc`, or `web`.
- **Web NFC Cancellation & Fallback**: When `NDEFReader` is present (Android Chrome), users can **Write NFC Tag** and **Verify Tag** (`scan()`), backed by `AbortController` cleanup on modal close or target switch. Browsers without `NDEFReader` (iOS Safari, desktop) gracefully present **Copy NFC URL** and **vCard (.vcf)** actions.
