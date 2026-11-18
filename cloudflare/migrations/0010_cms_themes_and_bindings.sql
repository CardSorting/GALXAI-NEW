-- [LAYER: INFRASTRUCTURE]
-- Commission 20: Microsite Theme & Template System (versioned manifests, per-site bindings, behavioral telemetry)

CREATE TABLE IF NOT EXISTS cms_themes (
    theme_id TEXT NOT NULL,
    version TEXT NOT NULL,
    schema_version INTEGER NOT NULL CHECK (schema_version >= 1),
    name TEXT NOT NULL,
    category TEXT NOT NULL,
    is_builtin INTEGER NOT NULL DEFAULT 0 CHECK (is_builtin IN (0, 1)),
    owner_tenant_id TEXT,
    surface_mode TEXT NOT NULL,
    layout_mode TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'deprecated', 'retired')),
    theme_json TEXT NOT NULL CHECK (json_valid(theme_json)),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (theme_id, version)
);

CREATE INDEX IF NOT EXISTS idx_cms_themes_category_status
    ON cms_themes (category, status, is_builtin);

CREATE INDEX IF NOT EXISTS idx_cms_themes_owner
    ON cms_themes (owner_tenant_id, theme_id);

CREATE TABLE IF NOT EXISTS cms_site_theme_bindings (
    tenant_id TEXT NOT NULL,
    app_id TEXT NOT NULL,
    theme_id TEXT NOT NULL,
    theme_version TEXT NOT NULL,
    schema_version INTEGER NOT NULL DEFAULT 1,
    overrides_json TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(overrides_json)),
    rollback_history_json TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(rollback_history_json)),
    applied_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (tenant_id, app_id)
);

CREATE INDEX IF NOT EXISTS idx_cms_site_theme_bindings_theme
    ON cms_site_theme_bindings (theme_id, theme_version);

CREATE TABLE IF NOT EXISTS cms_theme_telemetry (
    scope_key TEXT NOT NULL,
    theme_id TEXT NOT NULL,
    previews INTEGER NOT NULL DEFAULT 0,
    applies INTEGER NOT NULL DEFAULT 0,
    rollbacks INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (scope_key, theme_id)
);
