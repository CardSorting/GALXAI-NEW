// [LAYER: DOMAIN]
//! Commission 18 Product Domain Integrity: Contracts C/D/E, Offer Resolution,
//! Discovery & URLs, Outbox Events, Projections, Staged Imports, and Security Guards (0% I/O).

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::cms::product_domain::{
    ProductRelationshipKind, PublishState, ResolvedConfiguration,
};
use crate::domain::FabricError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PriceBookEntry {
    pub price_book_id: String,
    pub storefront_id: String,
    pub market: String,
    pub currency: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub segment: Option<String>,
    pub unit_price_cents: i64,
    #[serde(default)]
    pub priority: i32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OfferResolutionContext {
    pub product_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_id: Option<String>,
    #[serde(default = "default_storefront")]
    pub storefront_id: String,
    #[serde(default = "default_market")]
    pub market: String,
    #[serde(default = "default_currency")]
    pub currency: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub customer_segment: Option<String>,
    #[serde(default = "default_one")]
    pub quantity: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promo_code: Option<String>,
    #[serde(default)]
    pub selections: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cart_subtotal_cents: Option<i64>,
}

fn default_storefront() -> String {
    "default".to_string()
}
fn default_market() -> String {
    "US".to_string()
}
fn default_currency() -> String {
    "USD".to_string()
}
fn default_one() -> i64 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedOffer {
    pub offer_key: String,
    pub product_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_id: Option<String>,
    pub variant_sku: String,
    pub variant_version: u32,
    pub storefront_id: String,
    pub market: String,
    pub currency: String,
    pub unit_price_cents: i64,
    pub price_basis: String,
    pub tax_treatment: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promo_code: Option<String>,
    pub promo_discount_cents: i64,
    pub available_qty: i64,
    pub availability_confirmed: bool,
    pub min_qty: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_qty: Option<i64>,
    pub policy_version: String,
    pub product_version: u32,
    pub source_version: u64,
    pub eligible: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ineligible_reason: Option<String>,
    pub evaluated_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config_snapshot: Option<ResolvedConfiguration>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlugHistoryEntry {
    pub slug: String,
    pub storefront_id: String,
    pub product_id: String,
    pub is_canonical: bool,
    pub created_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retired_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UrlResolutionOutcome {
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub canonical_slug: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub canonical_url: Option<String>,
    pub http_status: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductRecommendationItem {
    pub product_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_id: Option<String>,
    pub title: String,
    pub slug: String,
    pub price_cents: i64,
    pub currency: String,
    pub relationship_kind: ProductRelationshipKind,
    pub source_product_id: String,
    pub compatibility_evaluated: bool,
    pub eligible: bool,
    pub sponsored: bool,
    pub policy_version: String,
    pub storefront_id: String,
    pub market: String,
    pub evaluated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CartRevalidationStatus {
    CurrentValid,
    RevalidationRequired,
    TermsChangedActionRequired,
    Unavailable,
    Ineligible,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CartLineValidation {
    pub product_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_id: Option<String>,
    pub status: CartRevalidationStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub old_unit_price_cents: i64,
    pub new_unit_price_cents: i64,
    pub old_sku: String,
    pub new_sku: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CartRevalidationReport {
    pub overall_status: CartRevalidationStatus,
    pub lines: Vec<CartLineValidation>,
    pub validated_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quote_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quote_expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProductEventKind {
    ProductCreated,
    ProductDraftUpdated,
    ProductPublished,
    ProductUnpublished,
    ProductRetired,
    ProductSlugChanged,
    ProductVariantChanged,
    ProductRelationshipChanged,
    ProductPriceChanged,
    ProductAvailabilityChanged,
    OfferPolicyChanged,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductDomainEvent {
    pub event_id: String,
    pub seq: u64,
    pub kind: ProductEventKind,
    pub product_id: String,
    pub entity_version: u32,
    pub summary: String,
    pub correlation_id: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchProjectionDoc {
    pub product_id: String,
    pub slug: String,
    pub title: String,
    pub category: String,
    pub price_cents: i64,
    pub currency: String,
    pub publish_state: PublishState,
    #[serde(default)]
    pub storefront_visibility: BTreeMap<String, Vec<String>>,
    pub available_qty: i64,
    pub source_version: u32,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProductProjectionsState {
    #[serde(default)]
    pub source_version: u64,
    #[serde(default)]
    pub last_event_seq: u64,
    #[serde(default)]
    pub dirty: bool,
    #[serde(default)]
    pub search_index: Vec<SearchProjectionDoc>,
    #[serde(default)]
    pub quarantined_events: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rebuilt_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CatalogFindingSeverity {
    Critical,
    PolicyDependent,
    #[default]
    Warning,
    Informational,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogFinding {
    pub finding_id: String,
    pub product_id: String,
    pub severity: CatalogFindingSeverity,
    pub category: String,
    pub message: String,
    #[serde(default)]
    pub owner: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiver_until: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportBatchStatus {
    #[default]
    Staged,
    Validated,
    PartialFailed,
    Committed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StagedImportItem {
    pub external_id: String,
    pub sku: String,
    pub title: String,
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    pub price_cents: i64,
    #[serde(default)]
    pub initial_stock: i64,
    #[serde(default)]
    pub description_html: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogImportBatch {
    pub batch_id: String,
    pub source_system: String,
    pub transform_version: String,
    pub status: ImportBatchStatus,
    pub items: Vec<StagedImportItem>,
    #[serde(default)]
    pub committed_external_ids: Vec<String>,
    #[serde(default)]
    pub errors: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Normalizes a product URL slug consistently (`[a-z0-9-]`, max 96 chars).
pub fn normalize_product_slug(raw: &str) -> Result<String, FabricError> {
    let mut slug = String::with_capacity(raw.len().min(96));
    let mut prev_dash = false;
    for ch in raw.trim().to_ascii_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
            prev_dash = false;
        } else if !prev_dash && !slug.is_empty() {
            slug.push('-');
            prev_dash = true;
        }
        if slug.len() >= 96 {
            break;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.len() < 2 {
        return Err(FabricError::BadRequest(
            "product slug must contain at least 2 alphanumeric characters".to_string(),
        ));
    }
    Ok(slug)
}

fn decode_html_entities_for_xss_scan(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '&' {
            let mut entity = String::new();
            let mut terminated = false;
            while let Some(&next) = chars.peek() {
                let cap = if entity.starts_with('#') { 64 } else { 12 };
                if next == ';' || entity.len() >= cap {
                    if next == ';' {
                        chars.next();
                        terminated = true;
                    }
                    break;
                }
                if !next.is_ascii_alphanumeric() && next != '#' {
                    break;
                }
                entity.push(next);
                chars.next();
            }
            if let Some(hex_digits) = entity
                .strip_prefix("#x")
                .or_else(|| entity.strip_prefix("#X"))
            {
                let trimmed_hex = hex_digits.trim_start_matches('0');
                let hex_str = if trimmed_hex.is_empty() && !hex_digits.is_empty() {
                    "0"
                } else {
                    trimmed_hex
                };
                if let Ok(cp) = u32::from_str_radix(hex_str, 16) {
                    if let Some(decoded) = char::from_u32(cp) {
                        out.push(decoded);
                        continue;
                    }
                }
            } else if let Some(dec_digits) = entity.strip_prefix('#') {
                let trimmed_dec = dec_digits.trim_start_matches('0');
                let dec_str = if trimmed_dec.is_empty() && !dec_digits.is_empty() {
                    "0"
                } else {
                    trimmed_dec
                };
                if let Ok(cp) = dec_str.parse::<u32>() {
                    if let Some(decoded) = char::from_u32(cp) {
                        out.push(decoded);
                        continue;
                    }
                }
            } else if terminated {
                match entity.to_ascii_lowercase().as_str() {
                    "colon" => {
                        out.push(':');
                        continue;
                    }
                    "tab" => {
                        out.push('\t');
                        continue;
                    }
                    "newline" => {
                        out.push('\n');
                        continue;
                    }
                    "lt" => {
                        out.push('<');
                        continue;
                    }
                    "gt" => {
                        out.push('>');
                        continue;
                    }
                    "quot" => {
                        out.push('"');
                        continue;
                    }
                    "apos" => {
                        out.push('\'');
                        continue;
                    }
                    "amp" => {
                        out.push('&');
                        continue;
                    }
                    _ => {}
                }
            }
            out.push('&');
            out.push_str(&entity);
            if terminated {
                out.push(';');
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Validates and rejects unsafe markup / stored XSS payloads from product rich descriptions (Scenario L).
pub fn sanitize_rich_text_html(raw: &str) -> Result<String, FabricError> {
    let decoded = decode_html_entities_for_xss_scan(raw);
    let lower = format!(
        "{}\n{}",
        raw.to_ascii_lowercase(),
        decoded.to_ascii_lowercase()
    );
    let compact: String = lower
        .chars()
        .filter(|c| !c.is_ascii_whitespace() && !c.is_control())
        .collect();
    for forbidden in [
        "<script",
        "</script",
        "<iframe",
        "<object",
        "<embed",
        "<svg",
        "<math",
        "<details",
        "<meta",
        "<link",
        "<style",
        "<form",
        "<base",
        "<video",
        "<audio",
        "<source",
        "<button",
        "<input",
        "<marquee",
        "javascript:",
        "vbscript:",
        "data:text/html",
        "data:image/svg",
        "srcdoc=",
        "style=",
    ] {
        if lower.contains(forbidden) || compact.contains(forbidden) {
            return Err(FabricError::BadRequest(format!(
                "unsafe HTML/XSS construct '{forbidden}' rejected in product content"
            )));
        }
    }
    // Reject any inline HTML event handler attributes (on<name>=...) regardless of tag or whitespace.
    let bytes = lower.as_bytes();
    for idx in 0..bytes.len() {
        if idx + 4 <= bytes.len()
            && bytes[idx] == b'o'
            && bytes[idx + 1] == b'n'
            && bytes[idx + 2].is_ascii_alphabetic()
        {
            let prev_ok = idx == 0
                || !bytes[idx - 1].is_ascii_alphanumeric()
                    && bytes[idx - 1] != b'-'
                    && bytes[idx - 1] != b'_';
            if prev_ok {
                let mut j = idx + 2;
                while j < bytes.len() && bytes[j].is_ascii_alphabetic() {
                    j += 1;
                }
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < bytes.len() && bytes[j] == b'=' {
                    return Err(FabricError::BadRequest(
                        "unsafe inline event handler rejected in product content".to_string(),
                    ));
                }
            }
        }
    }
    Ok(raw.trim().chars().take(16_000).collect())
}

fn is_forbidden_media_ip(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v4) => {
            let o = v4.octets();
            let cgnat = o[0] == 100 && (o[1] & 0b1100_0000) == 64;
            let bench = o[0] == 198 && (o[1] == 18 || o[1] == 19);
            v4.is_unspecified()
                || v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_multicast()
                || v4.is_broadcast()
                || v4.is_documentation()
                || o[0] == 0
                || cgnat
                || bench
        }
        std::net::IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_forbidden_media_ip(std::net::IpAddr::V4(mapped));
            }
            let s = v6.segments();
            v6.is_unspecified()
                || v6.is_loopback()
                || v6.is_multicast()
                || (s[0] & 0xfe00) == 0xfc00
                || (s[0] & 0xffc0) == 0xfe80
                || (s[0] == 0x2001 && s[1] == 0x0db8)
        }
    }
}

/// Validates product media URLs against unsafe schemes and SSRF destinations (Scenario L).
pub fn validate_product_media_url(raw: &str) -> Result<String, FabricError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 1024
        || trimmed.contains('\\')
        || trimmed.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(FabricError::BadRequest(
            "media URL must be 1..=1024 printable non-backslash characters".to_string(),
        ));
    }
    if trimmed.starts_with('/') && !trimmed.starts_with("//") {
        return Ok(trimmed.to_string());
    }
    let Some(rest) = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("HTTPS://"))
        .or_else(|| {
            trimmed
                .get(..8)
                .filter(|p| p.eq_ignore_ascii_case("https://"))
                .map(|_| &trimmed[8..])
        })
    else {
        return Err(FabricError::BadRequest(
            "media URL must use relative path or https://".to_string(),
        ));
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err(FabricError::BadRequest(
            "invalid media URL authority".to_string(),
        ));
    }
    let host_raw = if authority.starts_with('[') {
        authority
            .split(']')
            .next()
            .unwrap_or("")
            .trim_start_matches('[')
    } else {
        authority.split(':').next().unwrap_or("")
    };
    let host = host_raw.trim_end_matches('.').to_ascii_lowercase();
    let numeric_dot_host = !host.is_empty()
        && host.split('.').all(|seg| {
            !seg.is_empty() && (seg.chars().all(|c| c.is_ascii_digit()) || seg.starts_with("0x"))
        });
    if host.is_empty()
        || host.contains('%')
        || matches!(
            host.as_str(),
            "localhost" | "metadata" | "metadata.google.internal"
        )
        || host.ends_with(".internal")
        || host.ends_with(".local")
        || host.ends_with(".localhost")
        || host.starts_with("0x")
        || host.chars().all(|c| c.is_ascii_digit())
        || (numeric_dot_host && host.parse::<std::net::IpAddr>().is_err())
        || (numeric_dot_host
            && host
                .split('.')
                .any(|seg| (seg.len() > 1 && seg.starts_with('0')) || seg.starts_with("0x")))
    {
        return Err(FabricError::BadRequest(
            "private or loopback media host rejected".to_string(),
        ));
    }
    if let Ok(ip) = host.parse::<std::net::IpAddr>() {
        if is_forbidden_media_ip(ip) {
            return Err(FabricError::BadRequest(
                "private or loopback media host rejected".to_string(),
            ));
        }
    }
    Ok(trimmed.to_string())
}
