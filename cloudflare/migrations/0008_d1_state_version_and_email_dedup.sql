-- [LAYER: INFRASTRUCTURE]
-- Cycle 4 D1 Schema Hardening: Monotonic state_version guard on order tracking cache
-- and idempotent inbound/outbound provider message deduplication index.

ALTER TABLE cms_order_tracking_cache
    ADD COLUMN state_version INTEGER NOT NULL DEFAULT 0;

CREATE UNIQUE INDEX IF NOT EXISTS idx_cms_email_messages_provider_id
    ON cms_email_messages (site_slug, direction, cf_message_id)
    WHERE cf_message_id IS NOT NULL;
