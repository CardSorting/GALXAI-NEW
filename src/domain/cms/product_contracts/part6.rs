// [LAYER: DOMAIN]
#![allow(unused_imports)]
//! Submodule 6 of `product_contracts` (0% I/O).

use crate::domain::cms::product_contracts::part1::*;
use crate::domain::cms::product_contracts::part2::*;
use crate::domain::cms::product_contracts::part3::*;
use crate::domain::cms::product_contracts::part4::*;
use crate::domain::cms::product_contracts::part5::*;
use crate::domain::cms::product_domain::{
    ProductRelationshipKind, PublishState, ResolvedConfiguration,
};
use crate::domain::FabricError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
        "<textarea",
        "<select",
        "<template",
        "<slot",
        "<noscript",
        "<title",
        "<xmp",
        "<plaintext",
        "<portal",
        "<frame",
        "<frameset",
        "<applet",
        "<body",
        "<html",
        "<head",
        "<dialog",
        "<marquee",
        "javascript:",
        "vbscript:",
        "data:text/html",
        "data:text/javascript",
        "data:application/javascript",
        "data:text/xml",
        "data:application/xml",
        "data:image/svg",
        "data:application/xhtml",
        "formaction=",
        "xlink:href",
        "xmlns=",
        "srcdoc=",
        "style=",
    ] {
        if lower.contains(forbidden) || compact.contains(forbidden) {
            return Err(FabricError::BadRequest(format!(
                "unsafe HTML/XSS construct '{forbidden}' rejected in product content"
            )));
        }
    }
    // Strip control chars (e.g. decoded &#9; tabs inside `oncl&#9;ick=`) while preserving word boundaries.
    let lower_no_ctrl: String = lower.chars().filter(|c| !c.is_control()).collect();
    for candidate in [lower.as_str(), lower_no_ctrl.as_str()] {
        let bytes = candidate.as_bytes();
        for idx in 0..bytes.len() {
            if idx + 4 <= bytes.len()
                && bytes[idx] == b'o'
                && bytes[idx + 1] == b'n'
                && bytes[idx + 2].is_ascii_alphabetic()
            {
                let prev_ok = idx == 0
                    || (!bytes[idx - 1].is_ascii_alphanumeric()
                        && bytes[idx - 1] != b'-'
                        && bytes[idx - 1] != b'_');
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
