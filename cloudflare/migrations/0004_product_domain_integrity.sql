-- [LAYER: INFRASTRUCTURE]
-- Commission 18: Product Domain Integrity D1 Schema Constraints, Versioning, Slug History,
-- Outbox Events, Projections, Typed Relationships, and Staged Resumable Imports.

CREATE TABLE IF NOT EXISTS cms_products_v2 (
    site_slug TEXT NOT NULL,
    product_id TEXT NOT NULL,
    canonical_slug TEXT NOT NULL,
    sku TEXT NOT NULL,
    title TEXT NOT NULL,
    category_id TEXT NOT NULL,
    price_cents INTEGER NOT NULL CHECK (price_cents >= 0),
    currency TEXT NOT NULL DEFAULT 'USD',
    publish_state TEXT NOT NULL CHECK (publish_state IN ('draft','review','scheduled','published','unpublished','retired')),
    version INTEGER NOT NULL DEFAULT 1,
    draft_version INTEGER NOT NULL DEFAULT 1,
    published_version INTEGER,
    retired_into_product_id TEXT,
    scheduled_publish_at TEXT,
    published_at TEXT,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (site_slug, product_id)
);

-- Authoritative uniqueness constraints for product SKUs and storefront canonical/active slugs
CREATE UNIQUE INDEX IF NOT EXISTS idx_cms_products_site_sku
    ON cms_products_v2 (site_slug, sku);

CREATE TABLE IF NOT EXISTS cms_product_variants (
    site_slug TEXT NOT NULL,
    variant_id TEXT NOT NULL,
    product_id TEXT NOT NULL,
    sku TEXT NOT NULL,
    label TEXT NOT NULL,
    price_cents INTEGER NOT NULL CHECK (price_cents >= 0),
    version INTEGER NOT NULL DEFAULT 1,
    min_qty INTEGER NOT NULL DEFAULT 1 CHECK (min_qty >= 1),
    max_qty INTEGER,
    retired INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (site_slug, variant_id),
    FOREIGN KEY (site_slug, product_id) REFERENCES cms_products_v2(site_slug, product_id) ON DELETE CASCADE
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_cms_variants_site_sku
    ON cms_product_variants (site_slug, sku);

CREATE TABLE IF NOT EXISTS cms_product_slugs (
    site_slug TEXT NOT NULL,
    storefront_id TEXT NOT NULL DEFAULT 'default',
    slug TEXT NOT NULL,
    product_id TEXT NOT NULL,
    is_canonical INTEGER NOT NULL DEFAULT 1,
    redirect_to_slug TEXT,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (site_slug, storefront_id, slug)
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_cms_product_slugs_unique
    ON cms_product_slugs (site_slug, storefront_id, slug);

CREATE TABLE IF NOT EXISTS cms_product_publication_versions (
    site_slug TEXT NOT NULL,
    product_id TEXT NOT NULL,
    version INTEGER NOT NULL,
    slug TEXT NOT NULL,
    price_cents INTEGER NOT NULL,
    currency TEXT NOT NULL,
    snapshot_json TEXT NOT NULL,
    published_by_user_id TEXT NOT NULL,
    published_at TEXT NOT NULL,
    PRIMARY KEY (site_slug, product_id, version)
);

CREATE TABLE IF NOT EXISTS cms_product_relationships (
    site_slug TEXT NOT NULL,
    relationship_id TEXT NOT NULL,
    source_product_id TEXT NOT NULL,
    target_product_id TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('related','compatible_accessory','alternative','upgrade','frequently_bought_together','cross_sell','up_sell')),
    verification_status TEXT NOT NULL CHECK (verification_status IN ('unverified','verified','rejected')),
    sort_order INTEGER NOT NULL DEFAULT 0,
    provenance TEXT NOT NULL,
    created_at TEXT NOT NULL,
    PRIMARY KEY (site_slug, relationship_id)
);

CREATE INDEX IF NOT EXISTS idx_cms_rel_source
    ON cms_product_relationships (site_slug, source_product_id, kind);

CREATE TABLE IF NOT EXISTS cms_product_events (
    site_slug TEXT NOT NULL,
    seq INTEGER NOT NULL,
    event_id TEXT NOT NULL,
    kind TEXT NOT NULL,
    product_id TEXT NOT NULL,
    entity_version INTEGER NOT NULL,
    summary TEXT NOT NULL,
    emitted_at TEXT NOT NULL,
    PRIMARY KEY (site_slug, seq)
);

CREATE TABLE IF NOT EXISTS cms_import_batches (
    site_slug TEXT NOT NULL,
    batch_id TEXT NOT NULL,
    source_system TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('staged','partially_committed','committed','rolled_back','failed')),
    total_rows INTEGER NOT NULL,
    applied_rows INTEGER NOT NULL DEFAULT 0,
    failed_rows INTEGER NOT NULL DEFAULT 0,
    last_checkpoint_key TEXT,
    payload_json TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (site_slug, batch_id)
);
