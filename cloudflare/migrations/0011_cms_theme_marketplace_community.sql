-- [LAYER: INFRASTRUCTURE]
-- Commission 20 (Marketplace Community Extension):
-- Theme reactions (likes/dislikes), saved favorites, star reviews, threaded comments, and helpful votes.

CREATE TABLE IF NOT EXISTS cms_theme_reactions (
    theme_id TEXT NOT NULL,
    tenant_id TEXT NOT NULL,
    vote TEXT NOT NULL CHECK (vote IN ('like', 'dislike')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (theme_id, tenant_id)
);

CREATE INDEX IF NOT EXISTS idx_cms_theme_reactions_theme
    ON cms_theme_reactions (theme_id, vote);

CREATE TABLE IF NOT EXISTS cms_theme_favorites (
    tenant_id TEXT NOT NULL,
    theme_id TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (tenant_id, theme_id)
);

CREATE TABLE IF NOT EXISTS cms_theme_reviews (
    comment_id TEXT PRIMARY KEY,
    theme_id TEXT NOT NULL,
    tenant_id TEXT NOT NULL,
    author_label TEXT NOT NULL,
    author_role TEXT NOT NULL,
    rating INTEGER CHECK (rating IS NULL OR (rating >= 1 AND rating <= 5)),
    headline TEXT,
    body TEXT NOT NULL,
    parent_comment_id TEXT,
    helpful_count INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE INDEX IF NOT EXISTS idx_cms_theme_reviews_theme
    ON cms_theme_reviews (theme_id, created_at DESC);

CREATE INDEX IF NOT EXISTS idx_cms_theme_reviews_parent
    ON cms_theme_reviews (parent_comment_id);

CREATE TABLE IF NOT EXISTS cms_theme_comment_helpful (
    comment_id TEXT NOT NULL,
    theme_id TEXT NOT NULL,
    tenant_id TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (comment_id, tenant_id)
);
