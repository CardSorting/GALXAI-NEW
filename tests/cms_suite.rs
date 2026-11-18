// [LAYER: UI]
//! Consolidated CMS, Commerce, Email & Portal integration test suite.

#[path = "common/c17_harness.rs"]
pub mod c17_harness;
#[path = "common/c18_harness.rs"]
pub mod c18_harness;
#[path = "common/env_guard.rs"]
pub mod env_guard;

#[path = "cms_mods/cms_bridge.rs"]
mod cms_bridge;
#[path = "cms_mods/cms_bridge_bio_chat.rs"]
mod cms_bridge_bio_chat;
#[path = "cms_mods/cms_c17_adversarial.rs"]
mod cms_c17_adversarial;
#[path = "cms_mods/cms_c17_fulfillment_returns.rs"]
mod cms_c17_fulfillment_returns;
#[path = "cms_mods/cms_c18_adversarial.rs"]
mod cms_c18_adversarial;
#[path = "cms_mods/cms_c18_discovery_imports.rs"]
mod cms_c18_discovery_imports;
#[path = "cms_mods/cms_c20_community.rs"]
mod cms_c20_community;
#[path = "cms_mods/cms_c20_themes.rs"]
mod cms_c20_themes;
#[path = "cms_mods/cms_cart_e2e.rs"]
mod cms_cart_e2e;
#[path = "cms_mods/cms_cloudflare_email_and_sync.rs"]
mod cms_cloudflare_email_and_sync;
#[path = "cms_mods/cms_domains.rs"]
mod cms_domains;
#[path = "cms_mods/cms_ops.rs"]
mod cms_ops;
#[path = "cms_mods/cms_ops_distributed.rs"]
mod cms_ops_distributed;
#[path = "cms_mods/cms_ops_hardening.rs"]
mod cms_ops_hardening;
#[path = "cms_mods/cms_order_ux_flows.rs"]
mod cms_order_ux_flows;
