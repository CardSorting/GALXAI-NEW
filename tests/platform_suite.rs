// [LAYER: UI]
//! Consolidated Platform, Cloudflare, Auth & Zenith regression test suite.

#[path = "common/c18_harness.rs"]
pub mod c18_harness;
#[path = "common/env_guard.rs"]
pub mod env_guard;
#[path = "common/zenith_harness.rs"]
pub mod zenith_harness;

#[path = "platform_mods/cloudflare_coordination.rs"]
mod cloudflare_coordination;
#[path = "platform_mods/cloudflare_native.rs"]
mod cloudflare_native;
#[path = "platform_mods/cloudflare_quotas.rs"]
mod cloudflare_quotas;
#[path = "platform_mods/heav3ns_cloudflare_clients.rs"]
mod heav3ns_cloudflare_clients;
#[path = "platform_mods/heav3ns_runtime.rs"]
mod heav3ns_runtime;
#[path = "platform_mods/platform_auth_journey.rs"]
mod platform_auth_journey;
#[path = "platform_mods/zenith_cms_hardening.rs"]
mod zenith_cms_hardening;
#[path = "platform_mods/zenith_commission_regressions.rs"]
mod zenith_commission_regressions;
#[path = "platform_mods/zenith_cycle2_regressions.rs"]
mod zenith_cycle2_regressions;
#[path = "platform_mods/zenith_cycle3_regressions.rs"]
mod zenith_cycle3_regressions;
#[path = "platform_mods/zenith_cycle4_regressions.rs"]
mod zenith_cycle4_regressions;
#[path = "platform_mods/zenith_hardening.rs"]
mod zenith_hardening;
