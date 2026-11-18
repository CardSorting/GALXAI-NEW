// [LAYER: DOMAIN]
//! Multi-tenant CMS domain module uniting HEAV3NS-PRESS core immutability,
//! HEAV3NS-MICRO page overlays, and React + TypeScript client bundles.

pub mod analytics;
pub mod app;
pub mod chat;
pub mod chat_commands;
pub mod commands;
pub mod i18n;
pub mod models;
pub mod ops_auth;
pub mod ops_commands;
pub mod ops_commerce;
pub mod ops_commerce_ext;
pub mod ops_support;
pub mod policy;
pub mod product_commands;
pub mod product_contracts;
pub mod product_domain;
pub mod runtime;
pub mod themes;

pub use analytics::{
    extract_bio_links_from_pages, extract_bio_profile, normalize_share_channel,
    sanitize_external_url, BioLinkRef, CmsSiteAnalytics, DailyVisitBucket,
};
pub use app::{CmsAppRecord, CmsPublishRecord, CmsSyndicationFeed};
pub use chat::{
    draft_owner_reply_from_site, normalize_chat_thread_status, sanitize_chat_csat_comment,
    sanitize_chat_email, sanitize_chat_sender_name, sanitize_chat_source_page, sanitize_chat_tags,
    sanitize_chat_topic, sanitize_chat_visited_pages, validate_chat_body, ChatSenderRole,
    CmsChatMessage, CmsChatThread,
};
pub use chat_commands::{PostChatMessageInput, PostChatOutcome};
pub use commands::{CreateCmsAppRequest, MicroUpdateRequest, PublishCmsRequest};
pub use i18n::{
    find_cms_locale, negotiate_cms_locale, normalize_cms_locale, resolve_page_fields,
    supported_cms_locales, ui_strings_for_locale, CmsLocaleSpec, CmsUiStrings, LocalizedPageCopy,
    SUPPORTED_CMS_LOCALES,
};
pub use models::{CmsPageOverlay, CmsPublishTarget, CmsVisibility};
pub use ops_auth::{
    authorize_role_change, authorize_staff, normalize_email, normalize_reason,
    permissions_for_role, role_has_permission, sync_customer_profile_on_role_change,
    validate_display_name, AccountKind, AuditOutcome, AuditRecord, CmsPermission, CmsRole,
    PortalSession, PortalUser, UserStatus,
};
pub use ops_commands::*;
pub use ops_commerce::*;
pub use ops_commerce_ext::*;
pub use ops_support::*;
pub use policy::{
    allocate_unique_slug, build_app_domain, build_app_url, build_immutable_press_manifest_file,
    extract_subdomain_from_host, validate_cms_slug, validate_custom_domain, validate_micro_files,
    validate_tenant_ownership, PARENT_CMS_DOMAIN, PRESS_RUNTIME_PATH,
};
pub use product_commands::*;
pub use product_contracts::*;
pub use product_domain::*;
pub use runtime::{CmsAppFile, CmsFileLayer, PressRuntimeManifest};
pub use themes::*;
