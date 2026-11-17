-- [LAYER: INFRASTRUCTURE]
-- Edge Commerce Caching (Carts & Order Tracking) and Cloudflare Email Service Audit Schema.

CREATE TABLE IF NOT EXISTS cms_order_tracking_cache (
    order_id TEXT PRIMARY KEY,
    site_slug TEXT NOT NULL,
    app_id TEXT NOT NULL,
    customer_id TEXT NOT NULL,
    customer_user_id TEXT,
    guest_uid TEXT,
    tracking_token_hash TEXT,
    customer_email_hash TEXT,
    recipient_email TEXT,
    owner_view_json TEXT NOT NULL,
    public_view_json TEXT NOT NULL,
    order_items_json TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE INDEX IF NOT EXISTS idx_cms_order_tracking_site_order
    ON cms_order_tracking_cache (site_slug, order_id);

CREATE INDEX IF NOT EXISTS idx_cms_order_tracking_app_order
    ON cms_order_tracking_cache (app_id, order_id);

CREATE INDEX IF NOT EXISTS idx_cms_order_tracking_email_hash
    ON cms_order_tracking_cache (site_slug, customer_email_hash);

CREATE TABLE IF NOT EXISTS cms_edge_carts (
    site_slug TEXT NOT NULL,
    identity_key TEXT NOT NULL,
    cart_json TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (site_slug, identity_key)
);

CREATE TABLE IF NOT EXISTS cms_email_messages (
    message_id TEXT PRIMARY KEY,
    site_slug TEXT NOT NULL,
    order_id TEXT,
    direction TEXT NOT NULL CHECK (direction IN ('outbound', 'inbound')),
    template_kind TEXT NOT NULL,
    sender_email TEXT NOT NULL,
    recipient_email TEXT NOT NULL,
    subject TEXT NOT NULL,
    status TEXT NOT NULL,
    cf_message_id TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE INDEX IF NOT EXISTS idx_cms_email_messages_site_order
    ON cms_email_messages (site_slug, order_id, created_at DESC);
