// [LAYER: DOMAIN]
//! Facebook Messenger-style live chat domain models & validation (0% I/O).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::cms::app::CmsAppRecord;
use crate::domain::errors::FabricError;

const MAX_CHAT_BODY_CHARS: usize = 2000;
const MAX_SENDER_NAME_CHARS: usize = 48;
const MAX_VISITED_PAGES: usize = 10;
const MAX_THREAD_TAGS: usize = 8;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatSenderRole {
    #[default]
    Visitor,
    Owner,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CmsChatMessage {
    pub id: String,
    pub thread_id: String,
    pub sender_role: ChatSenderRole,
    pub sender_name: String,
    pub body: String,
    #[serde(default)]
    pub is_internal: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CmsChatThread {
    pub thread_id: String,
    #[serde(default)]
    pub tenant_id: Option<String>,
    pub app_id: String,
    pub slug: String,
    pub visitor_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visitor_email: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visitor_locale: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_page: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topic: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub visited_pages: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default = "default_thread_status")]
    pub status: String,
    #[serde(default, skip_serializing)]
    pub visitor_token_hash: String,
    pub last_message_preview: String,
    pub unread_owner_count: u64,
    pub unread_visitor_count: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub csat_rating: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub csat_comment: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

fn default_thread_status() -> String {
    "open".to_string()
}

/// Validates thread status (`open` or `resolved`).
pub fn normalize_chat_thread_status(raw: &str) -> Result<&'static str, FabricError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "open" => Ok("open"),
        "resolved" | "closed" => Ok("resolved"),
        other => Err(FabricError::BadRequest(format!(
            "unsupported chat thread status '{other}'"
        ))),
    }
}

/// Sanitizes optional source page path/title captured when starting a chat.
pub fn sanitize_chat_source_page(raw: Option<&str>) -> Option<String> {
    let cleaned: String = raw?.chars().filter(|c| !c.is_control()).collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.chars().take(120).collect())
    }
}

/// Validates an optional pre-chat visitor email without rejecting casual visitors.
pub fn sanitize_chat_email(raw: Option<&str>) -> Option<String> {
    let trimmed = raw?.trim();
    if trimmed.is_empty()
        || trimmed.len() > 120
        || trimmed.chars().any(char::is_control)
        || !trimmed.contains('@')
        || !trimmed.contains('.')
    {
        return None;
    }
    Some(trimmed.to_string())
}

/// Validates and sanitizes an incoming chat message body.
pub fn validate_chat_body(raw: &str) -> Result<String, FabricError> {
    let cleaned: String = raw
        .chars()
        .filter(|&c| c == '\n' || !c.is_control())
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        return Err(FabricError::BadRequest(
            "chat message body cannot be empty".to_string(),
        ));
    }
    if trimmed.chars().count() > MAX_CHAT_BODY_CHARS {
        return Err(FabricError::BadRequest(format!(
            "chat message exceeds {MAX_CHAT_BODY_CHARS} character limit"
        )));
    }
    Ok(trimmed.to_string())
}

/// Sanitizes a display name for visitor or owner chat headers.
pub fn sanitize_chat_sender_name(raw: Option<&str>, fallback: &str) -> String {
    let cleaned: String = raw
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.chars().take(MAX_SENDER_NAME_CHARS).collect()
    }
}

/// Sanitizes an optional visitor conversation topic / department label.
pub fn sanitize_chat_topic(raw: Option<&str>) -> Option<String> {
    let cleaned: String = raw?.chars().filter(|c| !c.is_control()).collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.chars().take(32).collect())
    }
}

/// Sanitizes up to `MAX_VISITED_PAGES` recent path breadcrumbs for visitor journey context.
pub fn sanitize_chat_visited_pages(raw: Option<&[String]>) -> Vec<String> {
    let Some(items) = raw else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in items {
        if let Some(clean) = sanitize_chat_source_page(Some(item.as_str())) {
            if !out.contains(&clean) {
                out.push(clean);
            }
            if out.len() >= MAX_VISITED_PAGES {
                break;
            }
        }
    }
    out
}

/// Sanitizes owner-assigned conversation tags (lowercase, unique, max `MAX_THREAD_TAGS`).
pub fn sanitize_chat_tags(raw: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for item in raw {
        let cleaned: String = item
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ' '))
            .collect();
        let norm = cleaned.trim().to_ascii_lowercase().replace(' ', "-");
        if !norm.is_empty() && !out.contains(&norm) {
            out.push(norm.chars().take(24).collect());
            if out.len() >= MAX_THREAD_TAGS {
                break;
            }
        }
    }
    out
}

/// Sanitizes an optional short CSAT feedback comment.
pub fn sanitize_chat_csat_comment(raw: Option<&str>) -> Option<String> {
    let cleaned: String = raw?
        .chars()
        .filter(|&c| c == '\n' || !c.is_control())
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.chars().take(240).collect())
    }
}

/// Generates a grounded suggested reply for the site owner based strictly on
/// published CMS site metadata, page overlays, and the visitor's latest question (0% I/O).
pub fn draft_owner_reply_from_site(
    app: &CmsAppRecord,
    thread: &CmsChatThread,
    messages: &[CmsChatMessage],
) -> (String, Vec<String>) {
    let recent_visitor_text: String = messages
        .iter()
        .rev()
        .filter(|m| m.sender_role == ChatSenderRole::Visitor && !m.is_internal)
        .take(3)
        .map(|m| m.body.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let visitor_context = format!(
        "{} {} {}",
        recent_visitor_text,
        thread.last_message_preview,
        thread.topic.as_deref().unwrap_or("")
    );

    let query_words: Vec<String> = visitor_context
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() >= 3)
        .map(str::to_ascii_lowercase)
        .collect();

    let mut ranked: Vec<(usize, &crate::domain::cms::models::CmsPageOverlay)> = app
        .pages
        .iter()
        .filter(|page| {
            page.slug != "contact"
                && !page.slug.starts_with("contact-")
                && page.nav_placement.as_deref().map(str::trim) != Some("hidden")
        })
        .map(|page| {
            let sections_txt: String = page
                .sections
                .iter()
                .map(serde_json::Value::to_string)
                .collect::<Vec<_>>()
                .join(" ");
            let haystack = format!(
                "{} {} {} {} {} {}",
                page.slug,
                page.title,
                page.badge,
                page.summary,
                page.body.join(" "),
                sections_txt
            )
            .to_ascii_lowercase();
            let hits = query_words
                .iter()
                .filter(|w| haystack.contains(w.as_str()))
                .count();
            (hits, page)
        })
        .filter(|(hits, _)| *hits > 0)
        .collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0));

    let greeting = if thread.visitor_name.eq_ignore_ascii_case("Site Visitor") {
        "Hi there".to_string()
    } else {
        format!("Hi {}", thread.visitor_name)
    };

    if let Some((_, top_page)) = ranked.first() {
        let detail = if !top_page.summary.trim().is_empty() {
            top_page.summary.trim().to_string()
        } else if let Some(first_line) = top_page.body.first() {
            first_line.trim().to_string()
        } else {
            app.description.trim().to_string()
        };
        let refs: Vec<String> = ranked.iter().take(2).map(|(_, p)| p.slug.clone()).collect();
        let reply = format!(
            "{greeting}! Thanks for reaching out to {}. Regarding {}: {} Let me know if you'd like specific details or a walkthrough.",
            app.name, top_page.title, detail
        );
        (reply, refs)
    } else {
        let overview = if app.description.trim().is_empty() {
            format!("{} team is happy to help", app.name)
        } else {
            app.description.trim().trim_end_matches('.').to_string()
        };
        let topic_note = thread
            .topic
            .as_deref()
            .map(|t| format!(" about {t}"))
            .unwrap_or_default();
        let reply = format!(
            "{greeting}! Thanks for messaging {}{topic_note}. ({overview}.) Could you share a bit more detail so I can get you the exact answer right away?",
            app.name
        );
        (reply, Vec::new())
    }
}
